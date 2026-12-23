use crate::api::{GitHubClient, GitHubRepo};
use crate::error::{Error, Result, Warning, unix_timestamp_to_utc};
use crate::types::{
    CardData, CardKind, CommandOptions, ContributionYears, DEFAULT_COUNT, GistData, GistItem,
    LanguageShare, LanguagesData, RepoData, StatsData, Target, rounded_percent_tenths,
};
use std::{
    collections::BTreeMap,
    future::Future,
    pin::Pin,
    time::{SystemTime, UNIX_EPOCH},
};
pub type AggregateFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;
type ReposFut<'a, R> = AggregateFuture<'a, Vec<R>>;
type RepoFut<'a> = AggregateFuture<'a, RepoDetails>;
pub trait AggregateRepository {
    fn full_name(&self) -> &str;
    fn name(&self) -> &str;
    fn is_fork(&self) -> bool;
    fn stargazers_count(&self) -> u64;
    fn forks_count(&self) -> u64;
}
impl AggregateRepository for GitHubRepo {
    fn full_name(&self) -> &str {
        &self.full_name
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn is_fork(&self) -> bool {
        self.fork
    }
    fn stargazers_count(&self) -> u64 {
        self.stargazers_count
    }
    fn forks_count(&self) -> u64 {
        self.forks_count
    }
}
#[derive(Debug, Clone)]
pub struct StatsSource<R> {
    pub login: String,
    pub public_repos: u64,
    pub followers: u64,
    pub following: u64,
    pub repositories: Vec<R>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoDetails {
    pub owner: String,
    pub name: String,
    pub description: Option<String>,
    pub language: Option<String>,
    pub stars: u64,
    pub forks: u64,
    pub open_issues: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GistSource {
    pub id: String,
    pub description: Option<String>,
    pub updated_at: String,
    pub files: BTreeMap<String, Option<String>>,
}
pub trait AggregateApi {
    type Repository: AggregateRepository;
    fn stats<'a>(&'a self, login: &'a str) -> AggregateFuture<'a, StatsSource<Self::Repository>>;
    fn user_repositories<'a>(&'a self, login: &'a str) -> ReposFut<'a, Self::Repository>;
    fn languages_for_repositories<'a>(
        &'a self,
        repositories: &'a [Self::Repository],
    ) -> AggregateFuture<'a, Vec<BTreeMap<String, u64>>>;
    fn repository<'a>(&'a self, owner: &'a str, repo: &'a str) -> RepoFut<'a>;
    fn gists<'a>(&'a self, login: &'a str) -> AggregateFuture<'a, Vec<GistSource>>;
    fn take_warnings(&self) -> Vec<Warning>;
}
impl AggregateApi for GitHubClient {
    type Repository = GitHubRepo;
    fn stats<'a>(&'a self, login: &'a str) -> AggregateFuture<'a, StatsSource<GitHubRepo>> {
        Box::pin(async move {
            let api = self.fetch_stats_data(login).await?;
            Ok(StatsSource {
                login: api.user.login,
                public_repos: api.user.public_repos,
                followers: api.followers,
                following: api.following,
                repositories: api.repositories,
            })
        })
    }
    fn user_repositories<'a>(&'a self, login: &'a str) -> ReposFut<'a, GitHubRepo> {
        Box::pin(async move { self.fetch_user_repos(login).await })
    }
    fn languages_for_repositories<'a>(
        &'a self,
        repositories: &'a [GitHubRepo],
    ) -> AggregateFuture<'a, Vec<BTreeMap<String, u64>>> {
        Box::pin(async move {
            let maps = self.fetch_languages_for_repos(repositories).await?;
            Ok(maps
                .into_iter()
                .map(|entry| entry.languages.into_iter().collect())
                .collect())
        })
    }
    fn repository<'a>(&'a self, owner: &'a str, repo: &'a str) -> RepoFut<'a> {
        Box::pin(async move {
            let api = self.fetch_repo(owner, repo).await?;
            Ok(RepoDetails {
                owner: api.owner.login,
                name: api.name,
                description: api.description,
                language: api.language,
                stars: api.stargazers_count,
                forks: api.forks_count,
                open_issues: api.open_issues_count,
            })
        })
    }
    fn gists<'a>(&'a self, login: &'a str) -> AggregateFuture<'a, Vec<GistSource>> {
        Box::pin(async move {
            let gists = self.fetch_gists(login).await?;
            Ok(gists
                .into_iter()
                .map(|gist| GistSource {
                    id: gist.id,
                    description: gist.description,
                    updated_at: gist.updated_at,
                    files: gist
                        .files
                        .into_iter()
                        .map(|(name, file)| (name, file.language))
                        .collect(),
                })
                .collect())
        })
    }
    fn take_warnings(&self) -> Vec<Warning> {
        GitHubClient::take_warnings(self)
    }
}
pub trait AggregateOptions {
    fn kind(&self) -> CardKind;
    fn user_login(&self) -> Option<&str>;
    fn repository_target(&self) -> Option<(&str, &str)>;
    fn exclude_repositories(&self) -> &[String];
    fn exclude_forks(&self) -> bool;
    fn hidden_languages(&self) -> &[String];
    fn count(&self) -> Option<usize>;
}
impl AggregateOptions for CommandOptions {
    fn kind(&self) -> CardKind {
        self.kind
    }
    fn user_login(&self) -> Option<&str> {
        match &self.target {
            Target::User(login) => Some(login.as_str()),
            _ => None,
        }
    }
    fn repository_target(&self) -> Option<(&str, &str)> {
        match &self.target {
            Target::Repository { owner, repo } => Some((owner.as_str(), repo.as_str())),
            _ => None,
        }
    }
    fn exclude_repositories(&self) -> &[String] {
        &self.exclude_repos
    }
    fn exclude_forks(&self) -> bool {
        self.exclude_fork
    }
    fn hidden_languages(&self) -> &[String] {
        &self.hidden_languages
    }
    fn count(&self) -> Option<usize> {
        self.count.map(usize::from)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregatedCard {
    pub data: CardData,
    pub warnings: Vec<Warning>,
}
pub async fn aggregate_card<A, O>(client: &A, options: &O) -> Result<AggregatedCard>
where
    A: AggregateApi,
    O: AggregateOptions + ?Sized,
{
    let data = match options.kind() {
        CardKind::Stats => {
            let api = client.stats(user_login(options)?).await?;
            let (mut total_stars, mut total_forks, mut excluded) = (0u64, 0u64, 0u64);
            for repository in &api.repositories {
                if is_repository_excluded(repository, options.exclude_repositories()) {
                    excluded = excluded.saturating_add(1);
                    continue;
                }
                total_stars = total_stars.saturating_add(repository.stargazers_count());
                total_forks = total_forks.saturating_add(repository.forks_count());
            }
            let seconds = SystemTime::now().duration_since(UNIX_EPOCH);
            let seconds = seconds.unwrap_or_default().as_secs();
            let year = unix_timestamp_to_utc(seconds)[..4].parse().unwrap_or(1970);
            CardData::Stats(StatsData {
                login: api.login,
                public_repos: api.public_repos.saturating_sub(excluded),
                followers: api.followers,
                following: api.following,
                total_stars,
                total_forks,
                contribution_years: ContributionYears::from_current(year),
            })
        }
        CardKind::Languages => {
            let mut repositories = client.user_repositories(user_login(options)?).await?;
            repositories.retain(|repository| {
                (!options.exclude_forks() || !repository.is_fork())
                    && !is_repository_excluded(repository, options.exclude_repositories())
            });
            let language_maps = client.languages_for_repositories(&repositories).await?;
            let mut totals: BTreeMap<String, u64> = BTreeMap::new();
            for (language, bytes) in language_maps.into_iter().flatten() {
                let total = totals.entry(language).or_insert(0);
                *total = (*total).saturating_add(bytes);
            }
            let total_bytes = totals.values().copied().fold(0u64, u64::saturating_add);
            totals.retain(|_, bytes| *bytes != 0);
            let mut entries: Vec<_> = totals.into_iter().collect();
            entries.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let count = options.count().unwrap_or(usize::from(DEFAULT_COUNT));
            let h = options.hidden_languages();
            let languages = entries
                .into_iter()
                .filter(|(n, _)| !h.iter().any(|e| e.eq_ignore_ascii_case(n)))
                .take(count)
                .map(|(name, bytes)| LanguageShare {
                    percent_tenths: rounded_percent_tenths(bytes, total_bytes),
                    name,
                    bytes,
                })
                .collect();
            CardData::Languages(LanguagesData {
                total_bytes,
                languages,
            })
        }
        CardKind::Repo => {
            let (owner, repo) = options
                .repository_target()
                .ok_or_else(|| Error::args("OWNER/REPO target required"))?;
            let api = client.repository(owner, repo).await?;
            CardData::Repo(RepoData {
                owner: api.owner,
                name: api.name,
                description: api.description,
                language: api.language,
                stars: api.stars,
                forks: api.forks,
                open_issues: api.open_issues,
            })
        }
        CardKind::Gist => {
            let mut gists = client.gists(user_login(options)?).await?;
            gists.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
            let limit = options.count().unwrap_or(usize::from(DEFAULT_COUNT));
            let items = gists.into_iter().take(limit).map(gist_to_item).collect();
            CardData::Gist(GistData { items })
        }
    };
    let warnings = client.take_warnings();
    Ok(AggregatedCard { data, warnings })
}
fn gist_to_item(gist: GistSource) -> GistItem {
    let language = gist.files.values().find_map(Clone::clone);
    let name = gist.files.keys().next().cloned().unwrap_or(gist.id);
    GistItem {
        name,
        description: gist.description,
        language,
    }
}
fn user_login<O: AggregateOptions + ?Sized>(options: &O) -> Result<&str> {
    let login = options.user_login();
    login.ok_or_else(|| Error::args("user target required"))
}
fn is_repository_excluded(repository: &impl AggregateRepository, filters: &[String]) -> bool {
    filters.iter().any(|entry| {
        repository.name().eq_ignore_ascii_case(entry)
            || repository.full_name().eq_ignore_ascii_case(entry)
    })
}
