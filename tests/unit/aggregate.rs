use std::collections::BTreeMap;

use serde_json::Value;

use crate::aggregate::{
    AggregateApi, AggregateFuture, AggregateOptions, AggregateRepository, AggregatedCard,
    GistSource, RepoDetails, StatsSource, aggregate_card,
};
use crate::error::{Error, Warning};
use crate::types::{
    CardData, CardKind, GistData, LanguagesData, RepoData, StatsData, rounded_percent_tenths,
};

fn fixture_user() -> Value {
    serde_json::from_str(include_str!("../fixtures/user.json"))
        .expect("user fixture must be valid JSON")
}

fn fixture_repos() -> Vec<Value> {
    serde_json::from_str(include_str!("../fixtures/repos.json"))
        .expect("repositories fixture must be valid JSON")
}

fn fixture_languages() -> Value {
    serde_json::from_str(include_str!("../fixtures/languages_by_repo.json"))
        .expect("languages fixture must be valid JSON")
}

fn fixture_gists() -> Vec<Value> {
    serde_json::from_str(include_str!("../fixtures/gists.json"))
        .expect("gists fixture must be valid JSON")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MockRepo {
    full_name: String,
    name: String,
    fork: bool,
    stars: u64,
    forks: u64,
}

impl AggregateRepository for MockRepo {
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
        self.stars
    }

    fn forks_count(&self) -> u64 {
        self.forks
    }
}

struct MockApi {
    login: String,
    public_repos: u64,
    followers: u64,
    following: u64,
    repositories: Vec<MockRepo>,
    languages: BTreeMap<String, BTreeMap<String, u64>>,
    repo_details: RepoDetails,
    gists: Vec<GistSource>,
}

impl AggregateApi for MockApi {
    type Repository = MockRepo;

    fn stats<'a>(&'a self, _login: &'a str) -> AggregateFuture<'a, StatsSource<MockRepo>> {
        let source = StatsSource {
            login: self.login.clone(),
            public_repos: self.public_repos,
            followers: self.followers,
            following: self.following,
            repositories: self.repositories.clone(),
        };
        Box::pin(async move { Ok::<_, Error>(source) })
    }

    fn user_repositories<'a>(&'a self, _login: &'a str) -> AggregateFuture<'a, Vec<MockRepo>> {
        let repositories = self.repositories.clone();
        Box::pin(async move { Ok::<_, Error>(repositories) })
    }

    fn languages_for_repositories<'a>(
        &'a self,
        repositories: &'a [MockRepo],
    ) -> AggregateFuture<'a, Vec<BTreeMap<String, u64>>> {
        let maps = repositories
            .iter()
            .map(|repository| {
                self.languages
                    .get(repository.full_name())
                    .cloned()
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>();
        Box::pin(async move { Ok::<_, Error>(maps) })
    }

    fn repository<'a>(
        &'a self,
        _owner: &'a str,
        _repo: &'a str,
    ) -> AggregateFuture<'a, RepoDetails> {
        let details = self.repo_details.clone();
        Box::pin(async move { Ok::<_, Error>(details) })
    }

    fn gists<'a>(&'a self, _login: &'a str) -> AggregateFuture<'a, Vec<GistSource>> {
        let gists = self.gists.clone();
        Box::pin(async move { Ok::<_, Error>(gists) })
    }

    fn take_warnings(&self) -> Vec<Warning> {
        Vec::new()
    }
}

#[derive(Clone)]
struct TestOptions {
    kind: CardKind,
    user: Option<String>,
    repository: Option<(String, String)>,
    count: Option<usize>,
    exclude_fork: bool,
    hidden_languages: Vec<String>,
    exclude_repositories: Vec<String>,
}

impl TestOptions {
    fn for_user(kind: CardKind) -> Self {
        Self {
            kind,
            user: Some("octocat".to_owned()),
            repository: None,
            count: None,
            exclude_fork: false,
            hidden_languages: Vec::new(),
            exclude_repositories: Vec::new(),
        }
    }

    fn for_repository(owner: &str, repo: &str) -> Self {
        Self {
            kind: CardKind::Repo,
            user: None,
            repository: Some((owner.to_owned(), repo.to_owned())),
            count: None,
            exclude_fork: false,
            hidden_languages: Vec::new(),
            exclude_repositories: Vec::new(),
        }
    }
}

impl AggregateOptions for TestOptions {
    fn kind(&self) -> CardKind {
        self.kind
    }

    fn user_login(&self) -> Option<&str> {
        self.user.as_deref()
    }

    fn repository_target(&self) -> Option<(&str, &str)> {
        self.repository
            .as_ref()
            .map(|(owner, repo)| (owner.as_str(), repo.as_str()))
    }

    fn exclude_repositories(&self) -> &[String] {
        &self.exclude_repositories
    }

    fn exclude_forks(&self) -> bool {
        self.exclude_fork
    }

    fn hidden_languages(&self) -> &[String] {
        &self.hidden_languages
    }

    fn count(&self) -> Option<usize> {
        self.count
    }
}

fn parse_repositories() -> Vec<MockRepo> {
    fixture_repos()
        .into_iter()
        .map(|repository| MockRepo {
            full_name: repository
                .get("full_name")
                .and_then(Value::as_str)
                .expect("repository full_name must be a string")
                .to_owned(),
            name: repository
                .get("name")
                .and_then(Value::as_str)
                .expect("repository name must be a string")
                .to_owned(),
            fork: repository
                .get("fork")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            stars: repository
                .get("stargazers_count")
                .and_then(Value::as_u64)
                .expect("repository stargazers_count must be an integer"),
            forks: repository
                .get("forks_count")
                .and_then(Value::as_u64)
                .expect("repository forks_count must be an integer"),
        })
        .collect()
}

fn parse_languages() -> BTreeMap<String, BTreeMap<String, u64>> {
    fixture_languages()
        .as_object()
        .expect("languages fixture must be an object")
        .iter()
        .map(|(repository, languages)| {
            let entries = languages
                .as_object()
                .expect("repository languages must be an object")
                .iter()
                .map(|(language, bytes)| {
                    (
                        language.clone(),
                        bytes.as_u64().expect("language bytes must be an integer"),
                    )
                })
                .collect::<BTreeMap<_, _>>();
            (repository.clone(), entries)
        })
        .collect()
}

fn parse_repo_details() -> RepoDetails {
    let repositories = fixture_repos();
    let repository = repositories
        .first()
        .expect("repositories fixture must not be empty");
    let full_name = repository
        .get("full_name")
        .and_then(Value::as_str)
        .expect("repository full_name must be a string");
    let (owner, _) = full_name
        .split_once('/')
        .expect("repository full_name must contain '/'");
    RepoDetails {
        owner: owner.to_owned(),
        name: repository
            .get("name")
            .and_then(Value::as_str)
            .expect("repository name must be a string")
            .to_owned(),
        description: repository
            .get("description")
            .and_then(Value::as_str)
            .map(String::from),
        language: repository
            .get("language")
            .and_then(Value::as_str)
            .map(String::from),
        stars: repository
            .get("stargazers_count")
            .and_then(Value::as_u64)
            .expect("repository stargazers_count must be an integer"),
        forks: repository
            .get("forks_count")
            .and_then(Value::as_u64)
            .expect("repository forks_count must be an integer"),
        open_issues: repository
            .get("open_issues_count")
            .and_then(Value::as_u64)
            .unwrap_or(0),
    }
}

fn parse_gists() -> Vec<GistSource> {
    fixture_gists()
        .into_iter()
        .map(|gist| {
            let files = gist
                .get("files")
                .and_then(Value::as_object)
                .map(|files| {
                    files
                        .iter()
                        .map(|(name, file)| {
                            let language = file
                                .get("language")
                                .and_then(Value::as_str)
                                .map(String::from);
                            (name.clone(), language)
                        })
                        .collect::<BTreeMap<String, Option<String>>>()
                })
                .unwrap_or_default();
            GistSource {
                id: gist
                    .get("id")
                    .and_then(Value::as_str)
                    .expect("gist id must be a string")
                    .to_owned(),
                description: gist
                    .get("description")
                    .and_then(Value::as_str)
                    .map(String::from),
                updated_at: gist
                    .get("updated_at")
                    .and_then(Value::as_str)
                    .expect("gist updated_at must be a string")
                    .to_owned(),
                files,
            }
        })
        .collect()
}

fn mock_api() -> MockApi {
    let user = fixture_user();
    MockApi {
        login: user
            .get("login")
            .and_then(Value::as_str)
            .unwrap_or("octocat")
            .to_owned(),
        public_repos: user
            .get("public_repos")
            .and_then(Value::as_u64)
            .expect("user public_repos must be an integer"),
        followers: user.get("followers").and_then(Value::as_u64).unwrap_or(0),
        following: user.get("following").and_then(Value::as_u64).unwrap_or(0),
        repositories: parse_repositories(),
        languages: parse_languages(),
        repo_details: parse_repo_details(),
        gists: parse_gists(),
    }
}

fn with_exclusions(mut options: TestOptions, entries: &[&str]) -> TestOptions {
    options.exclude_repositories = entries.iter().map(|entry| String::from(*entry)).collect();
    options
}

fn with_hidden(mut options: TestOptions, entries: &[&str]) -> TestOptions {
    options.hidden_languages = entries.iter().map(|entry| String::from(*entry)).collect();
    options
}

fn stats_options_excluding(entries: &[&str]) -> TestOptions {
    with_exclusions(TestOptions::for_user(CardKind::Stats), entries)
}

fn language_options(exclude_fork: bool, count: usize) -> TestOptions {
    let mut options = TestOptions::for_user(CardKind::Languages);
    options.exclude_fork = exclude_fork;
    options.count = Some(count);
    options
}

fn gist_options(count: usize) -> TestOptions {
    let mut options = TestOptions::for_user(CardKind::Gist);
    options.count = Some(count);
    options
}

async fn run(api: &MockApi, options: &TestOptions) -> AggregatedCard {
    aggregate_card(api, options)
        .await
        .expect("mock API aggregation must succeed")
}

fn stats_data(card: &AggregatedCard) -> &StatsData {
    let CardData::Stats(data) = &card.data else {
        panic!("expected a stats card");
    };
    data
}

fn repo_data(card: &AggregatedCard) -> &RepoData {
    let CardData::Repo(data) = &card.data else {
        panic!("expected a repo card");
    };
    data
}

fn language_data(card: &AggregatedCard) -> &LanguagesData {
    let CardData::Languages(data) = &card.data else {
        panic!("expected a languages card");
    };
    data
}

fn gists_data(card: &AggregatedCard) -> &GistData {
    let CardData::Gist(data) = &card.data else {
        panic!("expected a gist card");
    };
    data
}

fn stats_totals(data: &StatsData) -> (u64, u64, u64) {
    (data.public_repos, data.total_stars, data.total_forks)
}

fn language_names(data: &LanguagesData) -> Vec<&str> {
    data.languages
        .iter()
        .map(|language| language.name.as_str())
        .collect()
}

fn language_pairs(data: &LanguagesData) -> Vec<(&str, u64)> {
    data.languages
        .iter()
        .map(|language| (language.name.as_str(), language.bytes))
        .collect()
}

fn language_bytes(data: &LanguagesData, name: &str) -> Option<u64> {
    data.languages
        .iter()
        .find(|language| language.name == name)
        .map(|language| language.bytes)
}

fn gist_names(data: &GistData) -> Vec<&str> {
    data.items.iter().map(|item| item.name.as_str()).collect()
}

fn gist_rows(data: &GistData) -> Vec<(&str, Option<&str>, Option<&str>)> {
    data.items
        .iter()
        .map(|item| {
            (
                item.name.as_str(),
                item.description.as_deref(),
                item.language.as_deref(),
            )
        })
        .collect()
}

#[tokio::test]
async fn stats_counts_public_repository_entries_including_forks_and_archived() {
    let repositories = fixture_repos();

    assert!(
        repositories
            .iter()
            .all(|repository| repository.get("private").and_then(Value::as_bool) == Some(false))
    );
    assert!(repositories.iter().any(|repository| {
        repository.get("name").and_then(Value::as_str) == Some("Spoon-Knife")
            && repository.get("fork").and_then(Value::as_bool) == Some(true)
    }));
    assert!(repositories.iter().any(|repository| {
        repository.get("name").and_then(Value::as_str) == Some("archived-legacy")
            && repository.get("archived").and_then(Value::as_bool) == Some(true)
    }));

    let api = mock_api();
    let card = run(&api, &TestOptions::for_user(CardKind::Stats)).await;
    let stats = stats_data(&card);

    assert_eq!(stats.public_repos, 8);
    assert_eq!(stats.total_stars, 11_219);
    assert_eq!(stats.total_forks, 1_679);
}

#[tokio::test]
async fn repo_card_maps_repository_details_through_production_aggregation() {
    let repositories = fixture_repos();
    let first = repositories
        .first()
        .expect("repositories fixture must not be empty");
    let full_name = first
        .get("full_name")
        .and_then(Value::as_str)
        .expect("repository full_name must be a string");
    let (owner, _) = full_name
        .split_once('/')
        .expect("repository full_name must contain '/'");
    let name = first
        .get("name")
        .and_then(Value::as_str)
        .expect("repository name must be a string");

    let api = mock_api();
    let options = TestOptions::for_repository(owner, name);
    let card = run(&api, &options).await;
    let data = repo_data(&card);

    assert_eq!(data.owner, owner);
    assert_eq!(data.name, name);
    assert_eq!(
        data.description,
        first
            .get("description")
            .and_then(Value::as_str)
            .map(String::from)
    );
    assert_eq!(
        data.language,
        first
            .get("language")
            .and_then(Value::as_str)
            .map(String::from)
    );
    assert_eq!(
        data.stars,
        first
            .get("stargazers_count")
            .and_then(Value::as_u64)
            .expect("repository stargazers_count must be an integer")
    );
    assert_eq!(
        data.forks,
        first
            .get("forks_count")
            .and_then(Value::as_u64)
            .expect("repository forks_count must be an integer")
    );
    assert_eq!(
        data.open_issues,
        first
            .get("open_issues_count")
            .and_then(Value::as_u64)
            .unwrap_or(0)
    );
}

#[tokio::test]
async fn exclude_repo_matches_full_name_or_short_name_ascii_case_insensitively() {
    let repositories = fixture_repos();
    assert!(repositories.iter().any(|repository| {
        repository.get("full_name").and_then(Value::as_str) == Some("octocat/Hello-World")
    }));

    let api = mock_api();
    let full_card = run(&api, &stats_options_excluding(&["octocat/Hello-World"])).await;
    let full = stats_totals(stats_data(&full_card));
    assert_eq!(full, (7, 9_677, 1_358));

    let short_card = run(&api, &stats_options_excluding(&["HELLO-WORLD"])).await;
    assert_eq!(stats_totals(stats_data(&short_card)), full);

    let unrelated_card = run(&api, &stats_options_excluding(&["hello", "octocat/Hello"])).await;
    assert_eq!(
        stats_totals(stats_data(&unrelated_card)),
        (8, 11_219, 1_679)
    );

    let deduplicated_card = run(
        &api,
        &stats_options_excluding(&["octocat/Hello-World", "hello-world", "octocat/Spoon-Knife"]),
    )
    .await;
    assert_eq!(
        stats_totals(stats_data(&deduplicated_card)),
        (6, 9_557, 1_313)
    );
}

#[tokio::test]
async fn languages_skip_forks_by_default_and_include_them_when_disabled() {
    let api = mock_api();

    let without_forks_card = run(&api, &language_options(true, 10)).await;
    let without_forks = language_data(&without_forks_card);
    assert_eq!(without_forks.total_bytes, 8_700);
    assert!(language_bytes(without_forks, "Python").is_none());
    assert!(language_bytes(without_forks, "CSS").is_none());
    assert!(language_bytes(without_forks, "Makefile").is_none());

    let with_forks_card = run(&api, &language_options(false, 10)).await;
    let with_forks = language_data(&with_forks_card);
    assert_eq!(with_forks.total_bytes, 12_284);
    assert_eq!(language_bytes(with_forks, "Python"), Some(2_048));
    assert_eq!(language_bytes(with_forks, "CSS"), Some(1_024));
    assert_eq!(language_bytes(with_forks, "Makefile"), Some(512));
}

#[tokio::test]
async fn languages_apply_exclude_repo_without_reweighting_or_double_counting() {
    let api = mock_api();

    let excluded_full_card = run(
        &api,
        &with_exclusions(language_options(false, 10), &["octocat/Hello-World"]),
    )
    .await;
    let excluded_full = language_data(&excluded_full_card);
    assert_eq!(excluded_full.total_bytes, 9_584);
    assert!(language_bytes(excluded_full, "Rust").is_none());
    assert!(language_bytes(excluded_full, "JavaScript").is_none());
    assert!(language_bytes(excluded_full, "Python").is_some());

    let excluded_short_card = run(
        &api,
        &with_exclusions(language_options(false, 10), &["HELLO-WORLD"]),
    )
    .await;
    let excluded_short = language_data(&excluded_short_card);
    assert_eq!(
        language_pairs(excluded_full),
        language_pairs(excluded_short)
    );

    let duplicated_card = run(
        &api,
        &with_exclusions(
            language_options(false, 10),
            &["octocat/Hello-World", "hello-world"],
        ),
    )
    .await;
    let duplicated = language_data(&duplicated_card);
    assert_eq!(language_pairs(excluded_full), language_pairs(duplicated));

    let excluded_fork_card = run(
        &api,
        &with_exclusions(language_options(false, 10), &["SPOON-KNIFE"]),
    )
    .await;
    let excluded_fork = language_data(&excluded_fork_card);
    assert_eq!(excluded_fork.total_bytes, 8_700);
    assert!(language_bytes(excluded_fork, "Python").is_none());
}

#[tokio::test]
async fn languages_sort_by_bytes_descending_then_utf8_name_ascending() {
    let api = mock_api();

    let without_forks_card = run(&api, &language_options(true, 10)).await;
    let without_forks = language_data(&without_forks_card);
    assert_eq!(
        language_names(without_forks),
        vec!["Ruby", "JavaScript", "Rust", "C", "Go", "Shell", "HTML"]
    );

    let with_forks_card = run(&api, &language_options(false, 10)).await;
    let with_forks = language_data(&with_forks_card);
    assert_eq!(
        language_names(with_forks),
        vec![
            "Ruby",
            "Python",
            "JavaScript",
            "Rust",
            "CSS",
            "C",
            "Go",
            "Shell",
            "Makefile",
            "HTML"
        ]
    );
}

#[tokio::test]
async fn language_percentages_round_to_one_decimal() {
    assert_eq!(rounded_percent_tenths(1, 3), 333);
    assert_eq!(rounded_percent_tenths(2, 3), 667);
    assert_eq!(rounded_percent_tenths(1, 8), 125);
    assert_eq!(rounded_percent_tenths(1, 16), 63);
    assert_eq!(rounded_percent_tenths(3, 16), 188);
    assert_eq!(rounded_percent_tenths(1, 7), 143);
    assert_eq!(rounded_percent_tenths(0, 10), 0);
    assert_eq!(rounded_percent_tenths(10, 10), 1000);

    let api = mock_api();
    let card = run(&api, &language_options(true, 10)).await;
    let data = language_data(&card);
    let percent = |name: &str| {
        data.languages
            .iter()
            .find(|language| language.name == name)
            .map(|language| language.percent_tenths)
            .expect("language must be present")
    };

    assert_eq!(data.total_bytes, 8_700);
    assert_eq!(language_bytes(data, "Ruby"), Some(3_000));
    assert_eq!(language_bytes(data, "JavaScript"), Some(1_200));
    assert_eq!(language_bytes(data, "Rust"), Some(1_200));
    assert_eq!(language_bytes(data, "C"), Some(1_000));
    assert_eq!(percent("Ruby"), 345);
    assert_eq!(percent("JavaScript"), 138);
    assert_eq!(percent("Rust"), 138);
    assert_eq!(percent("C"), 115);
}

#[tokio::test]
async fn hidden_languages_do_not_renormalize_percentages_and_apply_before_count_limit() {
    let api = mock_api();

    let without_rust_card = run(&api, &with_hidden(language_options(true, 5), &["rUsT"])).await;
    let without_rust = language_data(&without_rust_card);
    assert_eq!(
        language_names(without_rust),
        vec!["Ruby", "JavaScript", "C", "Go", "Shell"]
    );
    assert_eq!(without_rust.total_bytes, 8_700);
    let percent = |name: &str| {
        without_rust
            .languages
            .iter()
            .find(|language| language.name == name)
            .map(|language| language.percent_tenths)
            .expect("language must be present")
    };
    assert_eq!(percent("Ruby"), 345);
    assert_eq!(percent("JavaScript"), 138);

    let after_hiding_first_card =
        run(&api, &with_hidden(language_options(true, 2), &["ruby"])).await;
    let after_hiding_first = language_data(&after_hiding_first_card);
    assert_eq!(
        language_names(after_hiding_first),
        vec!["JavaScript", "Rust"]
    );

    let all_hidden_card = run(
        &api,
        &with_hidden(
            language_options(true, 5),
            &["ruby", "javascript", "rust", "c", "go", "shell", "html"],
        ),
    )
    .await;
    let all_hidden = language_data(&all_hidden_card);
    assert_eq!(all_hidden.total_bytes, 8_700);
    assert!(all_hidden.languages.is_empty());
}

#[tokio::test]
async fn zero_language_data_produces_empty_summary() {
    let mut api = mock_api();
    api.repositories
        .retain(|repository| repository.name == "zero-lang");

    let card = run(&api, &language_options(true, 10)).await;
    let data = language_data(&card);

    assert_eq!(data.total_bytes, 0);
    assert!(data.languages.is_empty());
}

#[tokio::test]
async fn gists_sort_by_updated_descending_then_id_ascending_and_take_count() {
    let api = mock_api();

    let card = run(&api, &gist_options(5)).await;
    let data = gists_data(&card);
    assert_eq!(
        gist_names(data),
        vec![
            "release-checklist.md",
            "parser.rs",
            "types.ts",
            "normalize.py",
            "pager.go"
        ]
    );

    let languages: Vec<Option<&str>> = data
        .items
        .iter()
        .map(|item| item.language.as_deref())
        .collect();
    assert_eq!(
        languages,
        vec![
            Some("Markdown"),
            Some("Rust"),
            Some("TypeScript"),
            Some("Python"),
            Some("Go")
        ]
    );

    let mut reversed_api = mock_api();
    reversed_api.gists.reverse();
    let reversed_card = run(&reversed_api, &gist_options(5)).await;
    assert_eq!(
        gist_rows(gists_data(&card)),
        gist_rows(gists_data(&reversed_card))
    );

    let limited_card = run(&api, &gist_options(3)).await;
    let limited = gists_data(&limited_card);
    assert_eq!(limited.items.len(), 3);
    assert_eq!(
        limited.items.last().map(|item| item.name.as_str()),
        Some("types.ts")
    );

    let all_card = run(&api, &gist_options(8)).await;
    let all = gists_data(&all_card);
    assert_eq!(all.items.len(), 8);
    assert_eq!(all.items[5].name, "notes");
    assert_eq!(all.items[5].description, None);
    assert_eq!(all.items[5].language, None);
    assert_eq!(all.items[6].name, "long-description.js");
    assert_eq!(all.items[7].name, "validate.sh");
    assert_eq!(all.items[7].language.as_deref(), Some("Shell"));
}

#[tokio::test]
async fn gist_name_and_language_use_deterministic_file_order() {
    let mut api = mock_api();
    let mut files = BTreeMap::new();
    files.insert("b.rs".to_owned(), Some("Rust".to_owned()));
    files.insert("a.txt".to_owned(), None);
    files.insert("c.md".to_owned(), Some("Markdown".to_owned()));
    api.gists = vec![GistSource {
        id: "custom-id".to_owned(),
        description: Some("multi-file gist".to_owned()),
        updated_at: "2024-01-01T00:00:00Z".to_owned(),
        files,
    }];

    let card = run(&api, &gist_options(1)).await;
    let data = gists_data(&card);
    assert_eq!(data.items.len(), 1);
    assert_eq!(data.items[0].name, "a.txt");
    assert_eq!(data.items[0].language.as_deref(), Some("Rust"));
    assert_eq!(
        data.items[0].description.as_deref(),
        Some("multi-file gist")
    );

    api.gists = vec![GistSource {
        id: "fallback-id".to_owned(),
        description: None,
        updated_at: "2024-01-02T00:00:00Z".to_owned(),
        files: BTreeMap::new(),
    }];
    let card = run(&api, &gist_options(1)).await;
    let data = gists_data(&card);
    assert_eq!(data.items.len(), 1);
    assert_eq!(data.items[0].name, "fallback-id");
    assert_eq!(data.items[0].description, None);
    assert_eq!(data.items[0].language, None);
}
