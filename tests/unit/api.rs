use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::api::{GitHubClient, GitHubOwner, GitHubRepo};
use crate::error::Error;

#[derive(Clone)]
struct RecordedRequest {
    method: String,
    target: String,
    headers: BTreeMap<String, String>,
    at: Instant,
}

impl RecordedRequest {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }
}

struct MockResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    delay: Duration,
    path_contains: Option<String>,
}

impl MockResponse {
    fn new(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
            delay: Duration::ZERO,
            path_contains: None,
        }
    }

    fn raw(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            body: body.as_ref().to_vec(),
            ..Self::new(status)
        }
    }

    fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_string(), value.into()));
        self
    }

    fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    fn for_path(mut self, needle: &str) -> Self {
        self.path_contains = Some(needle.to_string());
        self
    }
}

fn json_response(status: u16, body: impl Into<String>) -> MockResponse {
    let bytes = body.into().into_bytes();
    MockResponse::raw(status, bytes).with_header("Content-Type", "application/json")
}

struct ServerState {
    stop: AtomicBool,
    responses: Mutex<VecDeque<MockResponse>>,
    requests: Mutex<Vec<RecordedRequest>>,
    port: u16,
}

struct MockServer {
    addr: SocketAddr,
    state: Arc<ServerState>,
    thread: Option<JoinHandle<()>>,
}

impl MockServer {
    fn new(responses: Vec<MockResponse>) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind mock server");
        let addr = listener.local_addr().expect("read mock server address");
        let state = Arc::new(ServerState {
            stop: AtomicBool::new(false),
            responses: Mutex::new(VecDeque::from(responses)),
            requests: Mutex::new(Vec::new()),
            port: addr.port(),
        });
        let thread_state = Arc::clone(&state);
        let thread = thread::spawn(move || server_loop(listener, thread_state));
        Self {
            addr,
            state,
            thread: Some(thread),
        }
    }

    fn base_url(&self) -> String {
        format!("http://{}/", self.addr)
    }

    fn requests(&self) -> Vec<RecordedRequest> {
        self.state
            .requests
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn server_loop(listener: TcpListener, state: Arc<ServerState>) {
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                if state.stop.load(Ordering::SeqCst) {
                    break;
                }
                let state = Arc::clone(&state);
                thread::spawn(move || handle_connection(stream, state));
            }
            Err(_) => {
                if state.stop.load(Ordering::SeqCst) {
                    break;
                }
                thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

fn handle_connection(mut stream: TcpStream, state: Arc<ServerState>) {
    let Some(request) = read_request(&mut stream) else {
        return;
    };
    let target = request.target.clone();
    state
        .requests
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(request);

    let response = take_response(&state, &target);
    if !response.delay.is_zero() {
        thread::sleep(response.delay);
    }

    let base = format!("http://127.0.0.1:{}", state.port);
    let mut head = format!(
        "HTTP/1.1 {} {}\r\n",
        response.status,
        reason_phrase(response.status)
    );
    for (name, value) in &response.headers {
        let value = value.replace("{{BASE}}", &base);
        head.push_str(name);
        head.push_str(": ");
        head.push_str(&value);
        head.push_str("\r\n");
    }
    head.push_str("Connection: close\r\n");
    head.push_str(&format!("Content-Length: {}\r\n\r\n", response.body.len()));

    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&response.body);
    let _ = stream.flush();
}

fn take_response(state: &ServerState, target: &str) -> MockResponse {
    let mut queue = state
        .responses
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(index) = queue.iter().position(|response| {
        response
            .path_contains
            .as_deref()
            .is_none_or(|needle| target.contains(needle))
    }) {
        if let Some(response) = queue.remove(index) {
            return response;
        }
    }
    MockResponse::raw(500, &b"unexpected mock request"[..])
}

fn read_request(stream: &mut TcpStream) -> Option<RecordedRequest> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut data = Vec::new();
    let mut buffer = [0u8; 1024];

    loop {
        let read = stream.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        data.extend_from_slice(&buffer[..read]);
        if data.windows(4).any(|window| window == &b"\r\n\r\n"[..]) {
            break;
        }
        if data.len() > 65_536 {
            break;
        }
    }

    if data.is_empty() {
        return None;
    }

    let text = String::from_utf8_lossy(&data);
    let mut lines = text.split("\r\n");
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();

    let mut headers = BTreeMap::new();
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }

    Some(RecordedRequest {
        method,
        target,
        headers,
        at: Instant::now(),
    })
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Status",
    }
}

fn user_json(login: &str, public_repos: u64) -> String {
    format!(r#"{{"login":"{login}","public_repos":{public_repos}}}"#)
}

fn repo_json(owner: &str, name: &str, fork: bool) -> String {
    format!(
        r#"{{"name":"{name}","full_name":"{owner}/{name}","owner":{{"login":"{owner}"}},"description":null,"language":"Rust","stargazers_count":7,"forks_count":2,"open_issues_count":1,"fork":{fork},"private":false}}"#
    )
}

fn make_repo(owner: &str, name: &str) -> GitHubRepo {
    GitHubRepo {
        name: name.to_string(),
        full_name: format!("{owner}/{name}"),
        owner: GitHubOwner {
            login: owner.to_string(),
        },
        description: None,
        language: None,
        stargazers_count: 0,
        forks_count: 0,
        open_issues_count: 0,
        fork: false,
    }
}

fn error_text(error: &Error) -> String {
    format!("{error} | {error:?}").to_ascii_uppercase()
}

fn contains_code(text: &str, code: &str) -> bool {
    let upper = code.to_ascii_uppercase();
    if text.contains(upper.as_str()) {
        return true;
    }
    let compact_text = text.replace('_', "");
    let compact_code = upper.replace('_', "");
    compact_text.contains(compact_code.as_str())
}

fn assert_error_code(error: &Error, code: &str) {
    let text = error_text(error);
    assert!(
        contains_code(&text, code),
        "expected error code {code}, got {text}"
    );
}

#[tokio::test]
async fn unauthorized_maps_to_auth_without_retry() {
    let server = MockServer::new(vec![json_response(401, "{}")]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let error = client.fetch_user("octo").await.unwrap_err();

    assert_error_code(&error, "AUTH");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn forbidden_quota_maps_to_rate_limit_with_reset_time() {
    let response = json_response(403, "{}")
        .with_header("X-RateLimit-Remaining", "0")
        .with_header("X-RateLimit-Reset", "1700000000");
    let server = MockServer::new(vec![response]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let error = client.fetch_user("octo").await.unwrap_err();
    let text = error_text(&error);

    assert!(contains_code(&text, "RATE_LIMIT"), "got {text}");
    assert!(text.contains("2023"), "missing reset time: {text}");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn forbidden_permission_maps_to_api_forbidden() {
    let response = json_response(403, "{}").with_header("X-RateLimit-Remaining", "10");
    let server = MockServer::new(vec![response]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let error = client.fetch_user("octo").await.unwrap_err();

    assert_error_code(&error, "API_FORBIDDEN");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn not_found_maps_to_not_found() {
    let server = MockServer::new(vec![json_response(404, "{}")]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let error = client.fetch_user("octo").await.unwrap_err();

    assert_error_code(&error, "NOT_FOUND");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn status_429_maps_to_api_error_without_retry() {
    let server = MockServer::new(vec![json_response(429, "{}")]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let error = client.fetch_user("octo").await.unwrap_err();

    assert_error_code(&error, "API_ERROR");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn status_500_maps_to_api_error_without_retry() {
    let server = MockServer::new(vec![json_response(500, "{}")]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let error = client.fetch_user("octo").await.unwrap_err();

    assert_error_code(&error, "API_ERROR");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn bad_json_maps_to_api_response() {
    let server = MockServer::new(vec![json_response(200, "{not valid json")]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let error = client.fetch_user("octo").await.unwrap_err();

    assert_error_code(&error, "API_RESPONSE");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn cross_host_link_is_rejected() {
    let body = format!("[{}]", repo_json("octo", "one", false));
    let link = "<https://evil.example/users/octo/repos?page=2>; rel=\"next\"";
    let response = json_response(200, body).with_header("Link", link);
    let server = MockServer::new(vec![response]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let error = client.fetch_user_repos("octo").await.unwrap_err();

    assert_error_code(&error, "API_RESPONSE");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn pagination_follows_same_host_link_and_sorts_repositories() {
    let page_one = format!("[{}]", repo_json("octo", "bravo", false));
    let page_two = format!("[{}]", repo_json("octo", "alpha", false));
    let link = "<{{BASE}}/users/octo/repos?page=2&per_page=100>; rel=\"next\", <{{BASE}}/users/octo/repos?page=2&per_page=100>; rel=\"last\"";

    let server = MockServer::new(vec![
        json_response(200, page_one)
            .with_header("Link", link)
            .for_path("/users/octo/repos"),
        json_response(200, page_two).for_path("/users/octo/repos"),
    ]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let repositories = client.fetch_user_repos("octo").await.unwrap();

    assert_eq!(repositories.len(), 2);
    assert_eq!(repositories[0].name, "alpha");
    assert_eq!(repositories[1].name, "bravo");

    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].target.contains("per_page=100"));
    assert!(requests[1].target.contains("page=2"));
}

#[tokio::test]
async fn pagination_truncates_after_ten_pages_and_warns() {
    let mut responses = Vec::new();
    for page in 1..=10 {
        let next = page + 1;
        let link = format!(
            "<{{{{BASE}}}}/users/octo/repos?page={next}&per_page=100>; rel=\"next\", <{{{{BASE}}}}/users/octo/repos?page=1000&per_page=100>; rel=\"last\""
        );
        responses.push(
            json_response(200, "[]")
                .with_header("Link", link)
                .for_path("/users/octo/repos"),
        );
    }

    let server = MockServer::new(responses);
    let client = GitHubClient::with_base_url(&server.base_url(), Some("token".into()), 5).unwrap();
    let repositories = client.fetch_user_repos("octo").await.unwrap();
    let warnings = client.take_warnings();

    assert!(repositories.is_empty());
    assert_eq!(warnings.len(), 1);
    assert_eq!(server.requests().len(), 10);
}

#[tokio::test]
async fn retries_502_then_succeeds_with_expected_delays() {
    let server = MockServer::new(vec![
        json_response(502, "{}"),
        json_response(502, "{}"),
        json_response(200, user_json("octo", 11)),
    ]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let user = client.fetch_user("octo").await.unwrap();

    assert_eq!(user.login, "octo");
    assert_eq!(user.public_repos, 11);

    let requests = server.requests();
    assert_eq!(requests.len(), 3);
    assert!(requests[1].at.saturating_duration_since(requests[0].at) >= Duration::from_millis(200));
    assert!(requests[2].at.saturating_duration_since(requests[1].at) >= Duration::from_millis(450));
}

#[tokio::test]
async fn timeout_maps_to_network() {
    let response = json_response(200, user_json("octo", 1)).with_delay(Duration::from_millis(1500));
    let server = MockServer::new(vec![response]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 1).unwrap();
    let error = client.fetch_user("octo").await.unwrap_err();

    assert_error_code(&error, "NETWORK");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_language_requests_stop_and_choose_lexicographic_error() {
    let repositories = vec![
        make_repo("alpha", "one"),
        make_repo("beta", "two"),
        make_repo("gamma", "three"),
        make_repo("delta", "four"),
        make_repo("epsilon", "five"),
        make_repo("zeta", "six"),
    ];

    let server = MockServer::new(vec![
        json_response(404, "{}")
            .for_path("/repos/alpha/one/languages")
            .with_delay(Duration::from_millis(180)),
        json_response(500, "{}").for_path("/repos/beta/two/languages"),
        json_response(200, r#"{"Rust":100}"#)
            .for_path("/repos/gamma/three/languages")
            .with_delay(Duration::from_millis(300)),
        json_response(200, r#"{"Rust":100}"#)
            .for_path("/repos/delta/four/languages")
            .with_delay(Duration::from_millis(300)),
    ]);

    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let error = client
        .fetch_languages_for_repos(&repositories)
        .await
        .unwrap_err();

    assert_error_code(&error, "NOT_FOUND");
    let requests = server.requests();
    assert_eq!(requests.len(), 4);
    assert!(
        requests
            .iter()
            .all(|request| !request.target.contains("epsilon/five"))
    );
}

#[tokio::test]
async fn token_is_sent_only_as_bearer_and_is_redacted() {
    let secret = "ghp_super_secret_token_12345";
    let server = MockServer::new(vec![json_response(500, "{}")]);
    let client =
        GitHubClient::with_base_url(&server.base_url(), Some(secret.to_string()), 5).unwrap();
    let error = client.fetch_user("octo").await.unwrap_err();

    assert_error_code(&error, "API_ERROR");
    assert!(!error_text(&error).contains(secret));
    assert!(!format!("{client:?}").contains(secret));

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    let expected_authorization = format!("Bearer {secret}");

    assert_eq!(request.method, "GET");
    assert!(!request.target.contains(secret));
    assert_eq!(
        request.header("authorization"),
        Some(expected_authorization.as_str())
    );
    assert_eq!(
        request.header("accept"),
        Some("application/vnd.github+json")
    );
    assert_eq!(request.header("x-github-api-version"), Some("2022-11-28"));
    assert_eq!(request.header("user-agent"), Some("statforge/0.1.0"));
}

#[tokio::test]
async fn anonymous_rate_limit_header_produces_warning() {
    let response = json_response(200, user_json("octo", 2))
        .with_header("X-RateLimit-Remaining", "7")
        .with_header("X-RateLimit-Reset", "1700000000");
    let server = MockServer::new(vec![response]);
    let client = GitHubClient::with_base_url(&server.base_url(), None, 5).unwrap();
    let user = client.fetch_user("octo").await.unwrap();
    let warnings = client.take_warnings();

    assert_eq!(user.login, "octo");
    assert_eq!(warnings.len(), 1);
}
