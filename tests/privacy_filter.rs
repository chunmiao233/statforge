#![allow(dead_code)]

#[path = "../src/aggregate.rs"]
mod aggregate;
#[path = "../src/api.rs"]
mod api;
#[path = "../src/error.rs"]
mod error;
#[path = "../src/svg/mod.rs"]
mod svg;
#[path = "../src/themes.rs"]
mod themes;
#[path = "../src/types.rs"]
mod types;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::json;

use aggregate::aggregate_card;
use api::GitHubClient;
use types::{
    CardData, CardKind, ColorOverrides, CommandOptions, Layout, Locale, RankIcon, StatsHidden,
    Target,
};

struct MockServer {
    base_url: String,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    requested: Arc<Mutex<Vec<String>>>,
}

impl MockServer {
    fn start(routes: BTreeMap<String, String>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        listener
            .set_nonblocking(true)
            .expect("set mock listener nonblocking");
        let address = listener.local_addr().expect("mock server address");
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let requested = Arc::new(Mutex::new(Vec::new()));
        let thread_requested = Arc::clone(&requested);

        let handle = thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        respond(stream, &routes, &thread_requested);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            }
        });

        Self {
            base_url: format!("http://{address}/"),
            stop,
            handle: Some(handle),
            requested,
        }
    }

    fn requested(&self) -> Vec<String> {
        self.requested
            .lock()
            .expect("request log mutex poisoned")
            .clone()
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn respond(
    mut stream: TcpStream,
    routes: &BTreeMap<String, String>,
    requested: &Mutex<Vec<String>>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));

    let mut request = Vec::new();
    let mut buffer = [0u8; 1024];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                request.extend_from_slice(&buffer[..count]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }

    let request_text = String::from_utf8_lossy(&request);
    let path = request_text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("");
    requested
        .lock()
        .expect("request log mutex poisoned")
        .push(path.to_owned());

    let (status, body) = match routes.get(path) {
        Some(body) => (200, body.as_str()),
        None => (404, "{\"message\":\"Not Found\"}"),
    };
    let reason = if status == 200 { "OK" } else { "Not Found" };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn add_route(routes: &mut BTreeMap<String, String>, path: &str, body: serde_json::Value) {
    routes.insert(path.to_owned(), body.to_string());
}

fn base_options(kind: CardKind, target: Target) -> CommandOptions {
    let exclude_fork = kind.exclude_fork_default();
    CommandOptions {
        kind,
        target,
        output: PathBuf::from("card.svg"),
        token_env: "GITHUB_TOKEN".to_owned(),
        theme: "default".to_owned(),
        title: None,
        hide_title: false,
        locale: Locale::default(),
        layout: Layout::default(),
        hide_rank: false,
        rank_icon: RankIcon::default(),
        count: None,
        exclude_fork,
        hide_progress: false,
        show_owner: false,
        show_icons: false,
        line_height: 25,
        description_lines_count: 2,
        exclude_repos: Vec::new(),
        hidden_stats: StatsHidden::default(),
        hidden_languages: Vec::new(),
        colors: ColorOverrides::default(),
        force: false,
        timeout: Duration::from_secs(20),
    }
}

fn alice_repositories() -> serde_json::Value {
    json!([
        {
            "name": "private-repo",
            "full_name": "alice/private-repo",
            "owner": { "login": "alice" },
            "description": "private repository",
            "language": "C",
            "stargazers_count": 100,
            "forks_count": 50,
            "open_issues_count": 9,
            "fork": false,
            "private": true
        },
        {
            "name": "public-repo",
            "full_name": "alice/public-repo",
            "owner": { "login": "alice" },
            "description": "public repository",
            "language": "Rust",
            "stargazers_count": 7,
            "forks_count": 3,
            "open_issues_count": 1,
            "fork": false,
            "private": false
        }
    ])
}

#[tokio::test]
async fn private_repositories_do_not_enter_stats() {
    let mut routes = BTreeMap::new();
    add_route(
        &mut routes,
        "/users/alice",
        json!({ "login": "alice", "public_repos": 1 }),
    );
    add_route(
        &mut routes,
        "/users/alice/repos?per_page=100",
        alice_repositories(),
    );
    add_route(&mut routes, "/users/alice/followers?per_page=1", json!([]));
    add_route(&mut routes, "/users/alice/following?per_page=1", json!([]));
    add_route(
        &mut routes,
        "/users/alice/events/public?per_page=100",
        json!([]),
    );

    let server = MockServer::start(routes);
    let client = GitHubClient::with_base_url(&server.base_url, None, 20).expect("mock client");
    let options = base_options(CardKind::Stats, Target::User("alice".to_owned()));
    let aggregated = aggregate_card(&client, &options)
        .await
        .expect("stats aggregation succeeds");

    let CardData::Stats(stats) = aggregated.data else {
        panic!("expected stats card data");
    };
    assert_eq!(stats.public_repos, 1);
    assert_eq!(stats.total_stars, 7);
    assert_eq!(stats.total_forks, 3);
}

#[tokio::test]
async fn private_repositories_do_not_enter_top_languages() {
    let mut routes = BTreeMap::new();
    add_route(
        &mut routes,
        "/users/alice/repos?per_page=100",
        alice_repositories(),
    );
    add_route(
        &mut routes,
        "/repos/alice/public-repo/languages",
        json!({ "Rust": 80, "Go": 20 }),
    );

    let server = MockServer::start(routes);
    let client = GitHubClient::with_base_url(&server.base_url, None, 20).expect("mock client");
    let options = base_options(CardKind::Languages, Target::User("alice".to_owned()));
    let aggregated = aggregate_card(&client, &options)
        .await
        .expect("languages aggregation succeeds");

    let CardData::Languages(data) = aggregated.data else {
        panic!("expected languages card data");
    };
    assert_eq!(data.total_bytes, 100);
    assert_eq!(data.languages.len(), 2);
    assert_eq!(data.languages[0].name, "Rust");
    assert_eq!(data.languages[0].bytes, 80);
    assert_eq!(data.languages[0].percent_tenths, 800);
    assert_eq!(data.languages[1].name, "Go");
    assert_eq!(data.languages[1].bytes, 20);
    assert_eq!(data.languages[1].percent_tenths, 200);
    assert_eq!(
        server.requested(),
        vec![
            "/users/alice/repos?per_page=100".to_owned(),
            "/repos/alice/public-repo/languages".to_owned(),
        ]
    );
}

#[tokio::test]
async fn private_repository_card_is_rejected() {
    let mut routes = BTreeMap::new();
    add_route(
        &mut routes,
        "/repos/alice/private-repo",
        json!({
            "name": "private-repo",
            "full_name": "alice/private-repo",
            "owner": { "login": "alice" },
            "description": "private repository",
            "language": "C",
            "stargazers_count": 100,
            "forks_count": 50,
            "open_issues_count": 9,
            "fork": false,
            "private": true
        }),
    );

    let server = MockServer::start(routes);
    let client = GitHubClient::with_base_url(&server.base_url, None, 20).expect("mock client");
    let options = base_options(
        CardKind::Repo,
        Target::Repository {
            owner: "alice".to_owned(),
            repo: "private-repo".to_owned(),
        },
    );
    let result = aggregate_card(&client, &options).await;

    assert!(result.is_err());
    assert_eq!(
        server.requested(),
        vec!["/repos/alice/private-repo".to_owned()]
    );
}

#[tokio::test]
async fn non_public_gists_are_excluded() {
    let mut routes = BTreeMap::new();
    add_route(
        &mut routes,
        "/users/alice/gists?per_page=100",
        json!([
            {
                "id": "secret-gist",
                "description": "secret description",
                "updated_at": "2024-02-02T00:00:00Z",
                "files": {
                    "secret.txt": { "language": "Text" }
                },
                "public": false
            },
            {
                "id": "public-gist",
                "description": "public description",
                "updated_at": "2024-01-01T00:00:00Z",
                "files": {
                    "public.rs": { "language": "Rust" }
                },
                "public": true
            }
        ]),
    );

    let server = MockServer::start(routes);
    let client = GitHubClient::with_base_url(&server.base_url, None, 20).expect("mock client");
    let options = base_options(CardKind::Gist, Target::User("alice".to_owned()));
    let aggregated = aggregate_card(&client, &options)
        .await
        .expect("gist aggregation succeeds");

    let rendered = svg::render_card(&aggregated.data, &options).expect("gist render failed");
    assert!(!rendered.contains("secret-gist"));
    assert!(!rendered.contains("secret.txt"));
    assert!(!rendered.contains("secret description"));
    assert!(rendered.contains("public.rs"));
    assert!(rendered.contains("public description"));

    let CardData::Gist(data) = aggregated.data else {
        panic!("expected gist card data");
    };
    assert_eq!(data.items.len(), 1);
    let item = &data.items[0];
    assert_eq!(item.name, "public.rs");
    assert_eq!(item.description.as_deref(), Some("public description"));
    assert_eq!(item.language.as_deref(), Some("Rust"));
    assert_eq!(
        server.requested(),
        vec!["/users/alice/gists?per_page=100".to_owned()]
    );
}
