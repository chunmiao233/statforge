use crate::error::{Error, ErrorCode, Result, Warning, unix_timestamp_to_utc as to_utc};
use reqwest::{
    Client, Proxy,
    header::{
        ACCEPT, AUTHORIZATION, HeaderMap, HeaderName, HeaderValue, LINK, RETRY_AFTER, USER_AGENT,
    },
    redirect::Policy,
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    env,
    error::Error as StdError,
    fmt,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::task::JoinSet;
use url::Url;
pub const API_BASE_URL: &str = "https://api.github.com/";
const ACCEPT_VALUE: &str = "application/vnd.github+json";
const API_VERSION_VALUE: &str = "2022-11-28";
const USER_AGENT_VALUE: &str = "statforge/0.1.0";
const MAX_ATTEMPTS: u32 = 3;
const MAX_PAGES: usize = 10;
const MON: &str = "janfebmaraprmayjunjulaugsepoctnovdec";
const BYPASS: &str = "NO_PROXY";
const TLS_MARKERS: &str = "invalid peer certificate|invalid certificate|certificate verify|certificateerror|unknownissuer|unknown issuer|unknown ca|webpki|tls handshake|handshake failure|handshake_failure|fatal alert|notvalidforname";
const TLS_PHASE_MARKERS: &str = "tls|handshake";
const CONNECT_MARKERS: &str = "dns|lookup|refused|unreachable|no route|connect";
const PROXY_REJECT_MARKERS: &str = "proxy authentication|proxy authorization|proxy-authorization|proxy connect error: 40|proxy connect error: 41|unsuccessful tunnel|proxy error: 40|status code 40|403 forbidden|407 proxy|401 unauthorized|forbidden| 403| 407| 401";
const CONNECT_TIMEOUT_MARKERS: &str =
    "connect timeout|connection timed out|timed out connecting|connect timed out";
const TLS_REMEDY: &str = "Cannot reach api.github.com over verified TLS. Check the trusted CA bundle and any HTTPS inspection proxy.";
const PROXY_CHECK: &str = "Check the proxy host, port and running service.";
const PROXY_AUTH_CHECK: &str = "Check proxy CONNECT permissions or authentication.";
const CONNECT_CHECK: &str = "Check proxy CONNECT access and TLS trust.";
const BYPASS_DETAIL: &str =
    "Check NO_PROXY: the request bypassed the configured proxy for api.github.com.";
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GitHubUser {
    pub login: String,
    pub public_repos: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GitHubOwner {
    pub login: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GitHubRepo {
    pub name: String,
    pub full_name: String,
    pub owner: GitHubOwner,
    pub description: Option<String>,
    pub language: Option<String>,
    pub stargazers_count: u64,
    pub forks_count: u64,
    pub open_issues_count: u64,
    pub fork: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GistFile {
    pub language: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GitHubGist {
    pub id: String,
    pub description: Option<String>,
    pub updated_at: String,
    pub files: BTreeMap<String, GistFile>,
}
#[derive(Debug, Deserialize)]
struct RawRepo {
    #[serde(flatten)]
    repo: GitHubRepo,
    private: bool,
}
#[derive(Debug, Deserialize)]
struct RawGist {
    #[serde(flatten)]
    gist: GitHubGist,
    public: bool,
}
pub type LanguageMap = BTreeMap<String, u64>;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoLanguages {
    pub full_name: String,
    pub languages: LanguageMap,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsApiData {
    pub user: GitHubUser,
    pub repositories: Vec<GitHubRepo>,
    pub followers: u64,
    pub following: u64,
}
#[derive(Default)]
struct ClientState {
    anonymous_limit: Option<(u32, Option<String>)>,
    truncated: bool,
}
#[derive(Clone)]
pub struct GitHubClient {
    http: Client,
    base_url: Url,
    timeout: Duration,
    authorization: Option<HeaderValue>,
    route: Option<&'static str>,
    state: Arc<Mutex<ClientState>>,
}
impl fmt::Debug for GitHubClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let anonymous = self.authorization.is_none();
        write!(f, "GitHubClient {{ anonymous: {} }}", anonymous)
    }
}
impl GitHubClient {
    pub fn from_env(token_env_name: &str, timeout_seconds: u64) -> Result<Self> {
        if !valid_env_name(token_env_name) {
            return Err(Error::args(
                "token env name must match [A-Z][A-Z0-9_]{0,63}",
            ));
        }
        let token = match env::var(token_env_name) {
            Ok(value) => (!value.is_empty()).then_some(value),
            Err(env::VarError::NotPresent) => None,
            Err(_) => {
                return Err(Error::auth("token environment variable is not valid UTF-8"));
            }
        };
        let base_url = Url::parse(API_BASE_URL).map_err(|_| Error::network(""))?;
        Self::build(base_url, token, timeout_seconds)
    }
    pub fn with_base_url(base_url: &str, token: Option<String>, timeout: u64) -> Result<Self> {
        let base_url = Url::parse(base_url).map_err(|_| Error::args("bad URL"))?;
        Self::build(base_url, token, timeout)
    }
    fn build(mut base_url: Url, token: Option<String>, timeout_seconds: u64) -> Result<Self> {
        if !(1..=120).contains(&timeout_seconds) {
            return Err(Error::args("timeout must be 1-120s"));
        }
        if !matches!(base_url.scheme(), "http" | "https")
            || base_url.host_str().is_none()
            || !base_url.username().is_empty()
            || base_url.password().is_some()
        {
            return Err(Error::args(
                "API base URL must be an absolute HTTP or HTTPS origin",
            ));
        }
        base_url.set_query(None);
        base_url.set_fragment(None);
        if !base_url.path().ends_with('/') {
            base_url.set_path(&format!("{}/", base_url.path()));
        }
        let token = token.filter(|value| !value.is_empty());
        let authorization = token.as_deref().map(bearer_value).transpose()?;
        let mut headers = HeaderMap::new();
        let _ = headers.insert(ACCEPT, HeaderValue::from_static(ACCEPT_VALUE));
        let _ = headers.insert(
            HeaderName::from_static("x-github-api-version"),
            HeaderValue::from_static(API_VERSION_VALUE),
        );
        let _ = headers.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));
        let timeout = Duration::from_secs(timeout_seconds);
        let target = base_url.scheme() == "https"
            && base_url
                .host_str()
                .is_some_and(|host| host.eq_ignore_ascii_case("api.github.com"));
        let (route, proxy) = select_route(target)?;
        let mut builder = Client::builder()
            .default_headers(headers)
            .timeout(timeout)
            .connect_timeout(timeout)
            .redirect(Policy::none())
            .no_proxy();
        if let Some(proxy) = proxy {
            builder = builder.proxy(proxy);
        }
        let http = builder
            .build()
            .map_err(|_| Error::network("GitHub HTTP client initialization failed"))?;
        Ok(Self {
            http,
            base_url,
            timeout,
            authorization,
            route,
            state: Arc::new(Mutex::new(ClientState::default())),
        })
    }
    pub async fn fetch_stats_data(&self, user: &str) -> Result<StatsApiData> {
        let profile = self.fetch_user(user).await?;
        let repositories = self.fetch_user_repos(user).await?;
        let followers = self.fetch_count(user, "followers").await?;
        let following = self.fetch_count(user, "following").await?;
        let events_url = self.url(&format!("users/{user}/events/public?per_page=100"))?;
        let _: Vec<Value> = self.get_json(&events_url).await?;
        Ok(StatsApiData {
            user: profile,
            repositories,
            followers,
            following,
        })
    }
    pub async fn fetch_user(&self, user: &str) -> Result<GitHubUser> {
        self.get_json(&self.url(&format!("users/{user}"))?).await
    }
    pub async fn fetch_user_repos(&self, user: &str) -> Result<Vec<GitHubRepo>> {
        let first_url = self.url(&format!("users/{user}/repos?per_page=100"))?;
        let mut raw = self.paginate::<RawRepo>(first_url).await?;
        raw.retain(|repo| !repo.private);
        let mut repositories: Vec<GitHubRepo> = raw.into_iter().map(|raw| raw.repo).collect();
        repositories.sort_by(|a, b| a.full_name.cmp(&b.full_name));
        Ok(repositories)
    }
    async fn fetch_count(&self, user: &str, relation: &str) -> Result<u64> {
        let url = self.url(&format!("users/{user}/{relation}?per_page=1"))?;
        let (items, link) = self.get_json_with_link::<Vec<Value>>(&url).await?;
        let Some(link) = link.as_deref() else {
            return Ok(items.len() as u64);
        };
        match self.parse_links(link)? {
            (_, Some(last)) => link_page(&last).ok_or_else(|| Error::api_response("bad page")),
            (Some(_), None) => Err(Error::api_response("missing last relation")),
            (None, None) => Ok(items.len() as u64),
        }
    }
    pub async fn fetch_repo(&self, owner: &str, repository: &str) -> Result<GitHubRepo> {
        let url = self.url(&format!("repos/{owner}/{repository}"))?;
        let raw = self.get_json::<RawRepo>(&url).await?;
        if raw.private {
            return Err(Error::not_found("GitHub repository not found"));
        }
        Ok(raw.repo)
    }
    pub async fn fetch_languages(&self, owner: &str, repository: &str) -> Result<LanguageMap> {
        let url = self.url(&format!("repos/{owner}/{repository}/languages"))?;
        self.get_json(&url).await
    }
    pub async fn fetch_gists(&self, user: &str) -> Result<Vec<GitHubGist>> {
        let first_url = self.url(&format!("users/{user}/gists?per_page=100"))?;
        let mut raw = self.paginate::<RawGist>(first_url).await?;
        raw.retain(|gist| gist.public);
        let mut gists: Vec<GitHubGist> = raw.into_iter().map(|raw| raw.gist).collect();
        gists.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
        Ok(gists)
    }
    pub async fn fetch_languages_for_repos(
        &self,
        repositories: &[GitHubRepo],
    ) -> Result<Vec<RepoLanguages>> {
        let mut requests = Vec::with_capacity(repositories.len());
        for (index, repo) in repositories.iter().enumerate() {
            let path = format!("repos/{}/{}/languages", repo.owner.login, repo.name);
            requests.push((index, self.url(&path)?));
        }
        let mut results: Vec<Option<RepoLanguages>> = vec![None; repositories.len()];
        let mut pending = requests.into_iter();
        let mut tasks: JoinSet<(usize, String, Result<LanguageMap>)> = JoinSet::new();
        let mut selected: Option<(String, usize, Error)> = None;
        loop {
            while selected.is_none() && tasks.len() < 4 {
                let Some((index, url)) = pending.next() else {
                    break;
                };
                let client = self.clone();
                let url_text = url.as_str().to_owned();
                tasks.spawn(async move {
                    let outcome = client.get_json::<LanguageMap>(&url).await;
                    (index, url_text, outcome)
                });
            }
            let Some(joined) = tasks.join_next().await else {
                break;
            };
            let (index, url, outcome) = joined.unwrap_or_else(|_| {
                (
                    usize::MAX,
                    "\u{10FFFF}".to_owned(),
                    Err(Error::network("GitHub API language task failed")),
                )
            });
            match outcome {
                Ok(languages) => {
                    results[index] = Some(RepoLanguages {
                        full_name: repositories[index].full_name.clone(),
                        languages,
                    });
                }
                Err(error) => {
                    let key = (url.as_str(), index);
                    if selected
                        .as_ref()
                        .is_none_or(|(previous_url, previous_index, _)| {
                            key < (previous_url.as_str(), *previous_index)
                        })
                    {
                        selected = Some((url, index, error));
                    }
                }
            }
        }
        if let Some((_, _, error)) = selected {
            return Err(error);
        }
        results
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| Error::network("GitHub API language response is missing"))
    }
    pub fn take_warnings(&self) -> Vec<Warning> {
        let mut state = self.lock_state();
        let mut warnings = Vec::new();
        if let Some((remaining, reset_utc)) = state.anonymous_limit.take() {
            warnings.push(Warning::anonymous_rate_limit(remaining, reset_utc));
        }
        if std::mem::take(&mut state.truncated) {
            warnings.push(Warning::truncated());
        }
        warnings
    }
    fn url(&self, path: &str) -> Result<Url> {
        self.base_url.join(path).map_err(|_| Error::network(""))
    }
    async fn paginate<T: DeserializeOwned>(&self, first_url: Url) -> Result<Vec<T>> {
        let mut collected = Vec::new();
        let mut current_url = first_url;
        for page in 1..=MAX_PAGES {
            let (mut page_items, link_header) =
                self.get_json_with_link::<Vec<T>>(&current_url).await?;
            collected.append(&mut page_items);
            let Some(header) = link_header else {
                return Ok(collected);
            };
            match self.parse_links(&header)?.0 {
                None => return Ok(collected),
                Some(_) if page == MAX_PAGES => {
                    self.lock_state().truncated = true;
                    return Ok(collected);
                }
                Some(next) => current_url = next,
            }
        }
        Ok(collected)
    }
    fn parse_links(&self, header: &str) -> Result<(Option<Url>, Option<Url>)> {
        let mut next = None;
        let mut last = None;
        for part in header.split(',') {
            let (raw_url, params) = part
                .trim()
                .strip_prefix('<')
                .and_then(|text| text.split_once(">;"))
                .ok_or_else(|| Error::api_response("bad Link header"))?;
            let url = Url::parse(raw_url).map_err(|_| Error::api_response("bad URL"))?;
            if url.origin() != self.base_url.origin()
                || !url.username().is_empty()
                || url.password().is_some()
                || url.fragment().is_some()
                || !url.path().starts_with('/')
            {
                return Err(Error::api_response("Link must stay on API origin"));
            }
            let relation = params
                .split(';')
                .find_map(|parameter| {
                    let (name, value) = parameter.split_once('=')?;
                    let value = value.trim().trim_matches('"');
                    name.trim().eq_ignore_ascii_case("rel").then_some(value)
                })
                .unwrap_or("");
            for relation in relation.split_whitespace() {
                if relation.eq_ignore_ascii_case("next") {
                    next = Some(url.clone());
                } else if relation.eq_ignore_ascii_case("last") {
                    last = Some(url.clone());
                }
            }
        }
        Ok((next, last))
    }
    async fn get_json<T: DeserializeOwned>(&self, url: &Url) -> Result<T> {
        self.get_json_with_link(url).await.map(|(value, _)| value)
    }
    fn timeout_error(&self) -> Error {
        let route = match self.route {
            Some(name) if name != BYPASS => name,
            Some(_) => "outbound HTTPS (NO_PROXY bypass)",
            None => "direct outbound HTTPS",
        };
        net_err(format!(
            "Timed out reaching api.github.com within the {}s request budget. Check {route} latency or increase --timeout.",
            self.timeout.as_secs()
        ))
    }
    fn network_failure(&self, error: &reqwest::Error, request: &Url) -> Error {
        if error.is_timeout() {
            return self.timeout_error();
        }
        let texts = error_source_texts(error, request);
        if has_marker(&texts, TLS_MARKERS) {
            return net_err(TLS_REMEDY);
        }
        if let Some(name) = self.route.filter(|name| *name != BYPASS) {
            if has_marker(&texts, PROXY_REJECT_MARKERS) {
                return net_err(format!(
                    "Cannot reach api.github.com via {name}. {PROXY_AUTH_CHECK}"
                ));
            }
            if error.is_connect() || has_marker(&texts, CONNECT_MARKERS) {
                return net_err(format!(
                    "Cannot reach proxy configured by {name}. {PROXY_CHECK}"
                ));
            }
            return net_err(format!(
                "Cannot reach api.github.com via {name}. {CONNECT_CHECK}"
            ));
        }
        if self.route == Some(BYPASS) {
            return net_err(BYPASS_DETAIL);
        }
        Error::network("")
    }
    async fn get_json_with_link<T: DeserializeOwned>(
        &self,
        url: &Url,
    ) -> Result<(T, Option<String>)> {
        let deadline = Instant::now() + self.timeout;
        let mut attempt = 1;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(self.timeout_error());
            }
            let mut request = self.http.get(url.clone()).timeout(remaining);
            if let Some(authorization) = &self.authorization {
                request = request.header(AUTHORIZATION, authorization.clone());
            }
            let (error, after) = match request.send().await {
                Ok(response) => {
                    let (status, headers) = (response.status(), response.headers());
                    let status_code = status.as_u16();
                    let after = headers
                        .get(RETRY_AFTER)
                        .and_then(|value| value.to_str().ok())
                        .and_then(parse_retry_after);
                    let remaining = header_u64(headers, "x-ratelimit-remaining");
                    let reset = header_u64(headers, "x-ratelimit-reset").map(to_utc);
                    let retry = match status_code {
                        401 => {
                            return Err(Error::http_status(ErrorCode::Auth, status_code, None));
                        }
                        404 => {
                            return Err(Error::http_status(ErrorCode::NotFound, status_code, None));
                        }
                        403 if remaining == Some(0) || after.is_some() => {
                            return Err(rate_error(status_code, reset, after));
                        }
                        403 => {
                            return Err(Error::http_status(
                                ErrorCode::ApiForbidden,
                                status_code,
                                None,
                            ));
                        }
                        429 => return Err(Error::api_error(status_code)),
                        _ if remaining == Some(0) => {
                            return Err(rate_error(status_code, reset, after));
                        }
                        status @ 502..=504 => Some((Error::api_error(status), after)),
                        status if !(200..=299).contains(&status) => {
                            return Err(Error::api_error(status));
                        }
                        _ => None,
                    };
                    if let Some(retry) = retry {
                        retry
                    } else {
                        let link = headers
                            .get(LINK)
                            .map(|value| value.to_str().map(str::to_owned))
                            .transpose()
                            .map_err(|_| Error::api_response("invalid Link header"))?;
                        let bytes = response
                            .bytes()
                            .await
                            .map_err(|error| self.network_failure(&error, url))?;
                        let parsed = serde_json::from_slice::<T>(&bytes)?;
                        if let Some(remaining) =
                            remaining.and_then(|value| u32::try_from(value).ok())
                        {
                            self.note_anonymous_limit(remaining, reset);
                        }
                        return Ok((parsed, link));
                    }
                }
                Err(error) => {
                    let failure = self.network_failure(&error, url);
                    if !retryable_send_timeout(&error, url) {
                        return Err(failure);
                    }
                    (failure, None)
                }
            };
            if attempt >= MAX_ATTEMPTS {
                return Err(error);
            }
            let base = Duration::from_millis(if attempt == 1 { 250 } else { 500 });
            let delay = after.map_or(base, |value| base.max(value));
            if delay >= deadline.saturating_duration_since(Instant::now()) {
                return Err(error);
            }
            tokio::time::sleep(delay).await;
            attempt += 1;
        }
    }
    fn note_anonymous_limit(&self, remaining: u32, reset_utc: Option<String>) {
        if self.authorization.is_some() {
            return;
        }
        let mut state = self.lock_state();
        let entry = state.anonymous_limit.get_or_insert((u32::MAX, None));
        if remaining < entry.0 || (remaining == entry.0 && reset_utc.is_some()) {
            *entry = (remaining, reset_utc);
        }
    }
    fn lock_state(&self) -> MutexGuard<'_, ClientState> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }
}
fn invalid_proxy(name: &str) -> Error {
    net_err(format!(
        "Invalid {name} proxy URL. Use an HTTP or HTTPS proxy URL."
    ))
}
fn no_proxy_matches(value: &str) -> bool {
    value.split(',').any(|entry| {
        let entry = entry.trim().trim_start_matches('.').to_ascii_lowercase();
        entry == "*"
            || entry == "api.github.com"
            || "api.github.com".ends_with(&format!(".{entry}"))
    })
}
fn select_route(target: bool) -> Result<(Option<&'static str>, Option<Proxy>)> {
    if !target {
        return Ok((None, None));
    }
    let no_proxy = ["NO_PROXY", "no_proxy"]
        .into_iter()
        .find_map(|name| env::var(name).ok().filter(|value| !value.trim().is_empty()));
    if no_proxy.as_deref().is_some_and(no_proxy_matches) {
        return Ok((Some(BYPASS), None));
    }
    for name in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        let value = match env::var(name) {
            Ok(value) if !value.trim().is_empty() => value,
            Ok(_) | Err(env::VarError::NotPresent) => continue,
            Err(_) => return Err(invalid_proxy(name)),
        };
        let raw = value.trim();
        let scheme = raw
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
            || raw
                .get(..8)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"));
        if !scheme {
            return Err(invalid_proxy(name));
        }
        let url = Url::parse(raw).map_err(|_| invalid_proxy(name))?;
        if url.host_str().is_none()
            || url.query().is_some()
            || url.fragment().is_some()
            || !matches!(url.path(), "" | "/")
        {
            return Err(invalid_proxy(name));
        }
        let proxy = Proxy::https(url.as_str()).map_err(|_| invalid_proxy(name))?;
        return Ok((Some(name), Some(proxy)));
    }
    Ok((None, None))
}
fn strip_urls(mut text: String) -> String {
    while let Some(index) = text.find("://") {
        let bytes = text.as_bytes();
        let mut start = index;
        while start > 0
            && (bytes[start - 1].is_ascii_alphanumeric()
                || matches!(bytes[start - 1], b'+' | b'-' | b'.'))
        {
            start -= 1;
        }
        let after = &text[index + 3..];
        let end = after
            .find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '}' | ',' | '\'' | '"'))
            .map_or(text.len(), |offset| index + 3 + offset);
        text.replace_range(start..end, " ");
    }
    text
}
fn scrub_text(input: &str, request: &Url) -> String {
    let mut text = strip_urls(input.to_owned()).to_ascii_lowercase();
    let path = request.path().to_ascii_lowercase();
    let mut needles = vec![request.as_str().to_ascii_lowercase()];
    if path.len() > 1 {
        needles.push(path.clone());
        if let Some(stripped) = path.strip_prefix('/') {
            needles.push(stripped.to_owned());
        }
    }
    if let Some(query) = request.query() {
        needles.push(query.to_ascii_lowercase());
    }
    for needle in needles {
        if !needle.is_empty() {
            text = text.replace(&needle, " ");
        }
    }
    text
}
fn error_source_texts(error: &reqwest::Error, request: &Url) -> Vec<String> {
    let mut texts = Vec::new();
    let mut source = error.source();
    while let Some(item) = source {
        texts.push(scrub_text(&item.to_string(), request));
        texts.push(scrub_text(&format!("{item:?}"), request));
        source = item.source();
    }
    texts.push(scrub_text(&format!("{error:?}"), request));
    texts
}
fn has_marker(texts: &[String], markers: &str) -> bool {
    markers
        .split('|')
        .any(|marker| texts.iter().any(|text| text.contains(marker)))
}
fn retryable_send_timeout(error: &reqwest::Error, request: &Url) -> bool {
    if !error.is_timeout() || error.is_body() {
        return false;
    }
    let texts = error_source_texts(error, request);
    if has_marker(&texts, TLS_MARKERS) || has_marker(&texts, TLS_PHASE_MARKERS) {
        return false;
    }
    has_marker(&texts, CONNECT_TIMEOUT_MARKERS) || error.is_connect()
}
fn net_err(message: impl AsRef<str>) -> Error {
    Error::network_remedy(message)
}
fn header_u64(headers: &HeaderMap, name: &str) -> Option<u64> {
    ascii_u64(headers.get(name)?.to_str().ok()?.trim())
}
fn ascii_u64(value: &str) -> Option<u64> {
    let valid = value.bytes().all(|byte| byte.is_ascii_digit());
    value.parse().ok().filter(|_| valid)
}
fn link_page(url: &Url) -> Option<u64> {
    let value = url.query_pairs().find(|pair| pair.0 == "page")?.1;
    ascii_u64(value.as_ref()).filter(|page| *page > 0)
}
fn parse_retry_after(value: &str) -> Option<Duration> {
    let value = value.trim();
    ascii_u64(value).map(Duration::from_secs).or_else(|| {
        Some(Duration::from_secs(
            parse_http_date(value)?.saturating_sub(current_unix()?),
        ))
    })
}
fn parse_http_date(value: &str) -> Option<u64> {
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.len() != 6 || !parts[0].ends_with(',') || !parts[5].eq_ignore_ascii_case("GMT") {
        return None;
    }
    let (day, year) = (parts[1].parse::<u32>().ok()?, parts[3].parse::<i64>().ok()?);
    let month =
        (0..12).find(|index| parts[2].eq_ignore_ascii_case(&MON[index * 3..index * 3 + 3]))? as i64
            + 1;
    let year = year - i64::from(month <= 2);
    let mut time = parts[4].split(':').map(|part| part.parse::<u32>().ok());
    let (hour, minute, second) = (time.next()??, time.next()??, time.next()??);
    if time.next().is_some() || hour > 23 || minute > 59 || second > 59 || day == 0 || day > 31 {
        return None;
    }
    let (era, year_of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let days = era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100
        + (153 * ((month + 9) % 12) + 2) / 5
        + i64::from(day)
        - 1
        - 719_468;
    let seconds = days.checked_mul(86_400)?;
    let seconds = seconds.checked_add(i64::from(hour * 3_600 + minute * 60 + second))?;
    u64::try_from(seconds).ok()
}
fn current_unix() -> Option<u64> {
    Some(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs())
}
fn retry_reset_utc(after: Option<Duration>) -> Option<String> {
    Some(to_utc(current_unix()?.checked_add(after?.as_secs())?))
}
fn rate_error(status: u16, reset: Option<String>, after: Option<Duration>) -> Error {
    Error::http_status(
        ErrorCode::RateLimit,
        status,
        reset.or_else(|| retry_reset_utc(after)),
    )
}
fn bearer_value(token: &str) -> Result<HeaderValue> {
    let value = format!("Bearer {token}");
    let mut value = value
        .parse::<HeaderValue>()
        .map_err(|_| Error::auth("invalid token"))?;
    value.set_sensitive(true);
    Ok(value)
}
pub(crate) fn valid_env_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_uppercase()
        && bytes[1..]
            .iter()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || *byte == b'_')
}
