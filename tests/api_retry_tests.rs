#![allow(dead_code)]
#[path = "../src/api.rs"]
mod api;
#[path = "../src/error.rs"]
mod error;
use api::GitHubClient;
use error::ErrorCode;
use std::{
    io::{self, Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
#[derive(Clone)]
struct Response {
    status: u16,
    reason: &'static str,
    headers: Vec<(&'static str, String)>,
    body: String,
}
impl Response {
    fn new(status: u16, reason: &'static str, body: &str) -> Self {
        Self {
            status,
            reason,
            headers: Vec::new(),
            body: body.to_owned(),
        }
    }
    fn header(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }
    fn render(&self) -> Vec<u8> {
        let mut output = format!(
            "HTTP/1.1 {} {}\r\nConnection: close\r\nContent-Length: {}\r\n",
            self.status,
            self.reason,
            self.body.len()
        )
        .into_bytes();
        for (name, value) in &self.headers {
            output.extend_from_slice(name.as_bytes());
            output.extend_from_slice(b": ");
            output.extend_from_slice(value.as_bytes());
            output.extend_from_slice(b"\r\n");
        }
        output.extend_from_slice(b"\r\n");
        output.extend_from_slice(self.body.as_bytes());
        output
    }
}
struct MockServer {
    base: String,
    hits: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}
impl MockServer {
    fn new(responses: Vec<Response>) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind mock server");
        let address = listener.local_addr().expect("mock address");
        listener.set_nonblocking(true).expect("nonblocking server");
        let hits = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let hits_thread = Arc::clone(&hits);
        let stop_thread = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut index = 0usize;
            while !stop_thread.load(Ordering::SeqCst) && Instant::now() < deadline {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        hits_thread.fetch_add(1, Ordering::SeqCst);
                        // On Windows the accepted socket inherits the
                        // listener's non-blocking mode (unlike Unix), which
                        // makes reads return WouldBlock before the request
                        // arrives and the close reset the response. Force
                        // blocking mode so the read timeout applies.
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                        let mut request = Vec::new();
                        let mut buffer = [0_u8; 4096];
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
                        let response = responses
                            .get(index)
                            .cloned()
                            .unwrap_or_else(|| Response::new(500, "Internal Server Error", "{}"));
                        index += 1;
                        let bytes = response.render();
                        let _ = stream.write_all(&bytes);
                        let _ = stream.flush();
                        let _ = stream.shutdown(Shutdown::Both);
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base: format!("http://{address}/"),
            hits,
            stop,
            handle: Some(handle),
        }
    }
    fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
    fn client(&self, token: Option<&str>) -> GitHubClient {
        GitHubClient::with_base_url(&self.base, token.map(str::to_owned), 5).expect("client")
    }
}
impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
struct StallServer {
    base: String,
    hits: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}
impl StallServer {
    fn new() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind stall server");
        let address = listener.local_addr().expect("stall address");
        listener.set_nonblocking(true).expect("nonblocking stall");
        let hits = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let hits_thread = Arc::clone(&hits);
        let stop_thread = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            let mut held: Vec<TcpStream> = Vec::new();
            while !stop_thread.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        hits_thread.fetch_add(1, Ordering::SeqCst);
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
                        let mut request = Vec::new();
                        let mut buffer = [0_u8; 1024];
                        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                            match stream.read(&mut buffer) {
                                Ok(0) => break,
                                Ok(count) => request.extend_from_slice(&buffer[..count]),
                                Err(_) => break,
                            }
                        }
                        held.push(stream);
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
            drop(held);
        });
        Self {
            base: format!("http://{address}/"),
            hits,
            stop,
            handle: Some(handle),
        }
    }
    fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
    fn client(&self) -> GitHubClient {
        GitHubClient::with_base_url(&self.base, None, 1).expect("stall client")
    }
}
impl Drop for StallServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
#[tokio::test]
async fn auth_forbidden_not_found_include_http_status_without_retry() {
    let server = MockServer::new(vec![
        Response::new(401, "Unauthorized", "{}"),
        Response::new(403, "Forbidden", "{}"),
        Response::new(404, "Not Found", "{}"),
    ]);
    let token = "ghp_1234567890abcdef";
    let client = server.client(Some(token));
    let auth = client.fetch_user("octocat").await.unwrap_err();
    assert_eq!(auth.code(), ErrorCode::Auth);
    assert_eq!(auth.exit_code(), 5);
    let rendered = auth.render_with_secret(Some(token));
    assert!(
        rendered.starts_with("ERROR AUTH GitHub returned HTTP 401."),
        "{rendered}"
    );
    assert!(!rendered.contains(token));
    assert!(!format!("{client:?}").contains(token));
    let forbidden = client.fetch_user("octocat").await.unwrap_err();
    assert_eq!(forbidden.code(), ErrorCode::ApiForbidden);
    assert!(
        forbidden
            .render_with_secret(Some(token))
            .starts_with("ERROR API_FORBIDDEN GitHub returned HTTP 403."),
        "{forbidden:?}"
    );
    let missing = client.fetch_user("octocat").await.unwrap_err();
    assert_eq!(missing.code(), ErrorCode::NotFound);
    assert_eq!(missing.exit_code(), 3);
    assert!(
        missing
            .render_with_secret(Some(token))
            .starts_with("ERROR NOT_FOUND GitHub returned HTTP 404."),
        "{missing:?}"
    );
    assert_eq!(server.hits(), 3);
}
#[tokio::test]
async fn rate_limit_statuses_include_http_status_and_reset() {
    let quota = MockServer::new(vec![
        Response::new(403, "Forbidden", "{}")
            .header("x-ratelimit-remaining", "0")
            .header("x-ratelimit-reset", "1700000000"),
    ]);
    let error = quota.client(None).fetch_user("octocat").await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::RateLimit);
    assert_eq!(error.exit_code(), 4);
    let rendered = error.render_with_secret(None);
    assert!(rendered.contains("HTTP 403"), "{rendered}");
    assert!(rendered.contains("2023-11-14"), "{rendered}");
    assert!(rendered.contains("UTC"), "{rendered}");
    assert_eq!(quota.hits(), 1);
    let too_many = MockServer::new(vec![Response::new(429, "Too Many Requests", "{}")]);
    let error = too_many
        .client(None)
        .fetch_user("octocat")
        .await
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::ApiError);
    assert_eq!(error.exit_code(), 5);
    assert!(
        error
            .render_with_secret(None)
            .starts_with("ERROR API_ERROR GitHub returned HTTP 429."),
        "{error:?}"
    );
    assert_eq!(too_many.hits(), 1);
}
#[tokio::test]
async fn server_errors_retry_only_for_502_503_504() {
    let server = MockServer::new(vec![Response::new(500, "Internal Server Error", "{}")]);
    let error = server.client(None).fetch_user("octocat").await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::ApiError);
    assert_eq!(error.exit_code(), 5);
    assert!(
        error
            .render_with_secret(None)
            .starts_with("ERROR API_ERROR GitHub returned HTTP 500."),
        "{error:?}"
    );
    assert_eq!(server.hits(), 1);
    let recovered = MockServer::new(vec![
        Response::new(503, "Service Unavailable", "{}"),
        Response::new(504, "Gateway Timeout", "{}"),
        Response::new(200, "OK", "{\"login\":\"octocat\",\"public_repos\":2}"),
    ]);
    let user = recovered
        .client(None)
        .fetch_user("octocat")
        .await
        .expect("recover after retryable statuses");
    assert_eq!(user.login, "octocat");
    assert_eq!(recovered.hits(), 3);
    let failed = MockServer::new(vec![
        Response::new(502, "Bad Gateway", "{}"),
        Response::new(502, "Bad Gateway", "{}"),
        Response::new(502, "Bad Gateway", "{}"),
    ]);
    let error = failed.client(None).fetch_user("octocat").await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::ApiError);
    assert!(
        error
            .render_with_secret(None)
            .starts_with("ERROR API_ERROR GitHub returned HTTP 502."),
        "{error:?}"
    );
    assert_eq!(failed.hits(), 3);
}
#[tokio::test]
async fn bad_json_and_cross_origin_link_are_api_response() {
    let invalid = MockServer::new(vec![Response::new(200, "OK", "{\"login\":\"octocat\"}")]);
    let error = invalid
        .client(None)
        .fetch_user("octocat")
        .await
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::ApiResponse);
    assert_eq!(error.exit_code(), 5);
    assert!(
        error
            .render_with_secret(None)
            .starts_with("ERROR API_RESPONSE GitHub returned an invalid response"),
        "{error:?}"
    );
    assert_eq!(invalid.hits(), 1);
    let link = MockServer::new(vec![
        Response::new(200, "OK", "[]").header("Link", "<https://evil.example/next>; rel=\"next\""),
    ]);
    let error = link
        .client(None)
        .fetch_user_repos("octocat")
        .await
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::ApiResponse);
    assert_eq!(link.hits(), 1);
}
#[tokio::test]
async fn send_phase_response_timeout_is_network_without_retry() {
    let server = StallServer::new();
    let error = server.client().fetch_user("octocat").await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::Network);
    assert_eq!(error.exit_code(), 5);
    assert!(
        error
            .render_with_secret(None)
            .starts_with("ERROR NETWORK Timed out reaching api.github.com"),
        "{error:?}"
    );
    assert_eq!(server.hits(), 1);
}
