#![allow(dead_code)]
use std::{
    env, fs,
    io::{self, Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    path::Path,
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
const FORBIDDEN_RESPONSE: &str =
    "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
const AUTH_REQUIRED_RESPONSE: &str = "HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"statforge\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
struct MockProxy {
    url: String,
    port: u16,
    hits: Arc<AtomicUsize>,
    requests: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}
impl MockProxy {
    fn start(response: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock proxy");
        let port = listener.local_addr().expect("proxy address").port();
        listener.set_nonblocking(true).expect("nonblocking proxy");
        let hits = Arc::new(AtomicUsize::new(0));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let hits_thread = Arc::clone(&hits);
        let requests_thread = Arc::clone(&requests);
        let stop_thread = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            while !stop_thread.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        hits_thread.fetch_add(1, Ordering::SeqCst);
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                        let request = read_request(&mut stream);
                        requests_thread
                            .lock()
                            .unwrap_or_else(|error| error.into_inner())
                            .push(request);
                        let _ = stream.write_all(response.as_bytes());
                        let _ = stream.flush();
                        let _ = stream.shutdown(Shutdown::Both);
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            url: format!("http://127.0.0.1:{port}"),
            port,
            hits,
            requests,
            stop,
            handle: Some(handle),
        }
    }
    fn url(&self) -> &str {
        &self.url
    }
    fn port(&self) -> u16 {
        self.port
    }
    fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
    fn requests(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }
}
impl Drop for MockProxy {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
fn read_request(stream: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut buffer = [0_u8; 2048];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                request.extend_from_slice(&buffer[..count]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") || request.len() > 16384 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&request).into_owned()
}
fn command(kind: &str, target: &str, output: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_statforge"));
    command.env_clear();
    for key in ["PATH", "SYSTEMROOT", "WINDIR", "TEMP", "TMP", "TMPDIR"] {
        if let Some(value) = env::var_os(key) {
            command.env(key, value);
        }
    }
    command.arg(kind).arg(target).arg("-o").arg(output);
    command
}
fn first_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .next()
        .unwrap_or("")
        .to_owned()
}
fn stderr(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
fn directory_entries(path: &Path) -> usize {
    fs::read_dir(path)
        .expect("read temporary directory")
        .count()
}
fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind free port");
    let port = listener.local_addr().expect("free address").port();
    drop(listener);
    port
}
#[test]
fn invalid_proxy_scheme_is_rejected_before_connecting() {
    let proxy = MockProxy::start(FORBIDDEN_RESPONSE);
    let workspace = tempfile::tempdir().expect("tempdir");
    let output = workspace.path().join("card.svg");
    let mut cmd = command("stats", "octocat", &output);
    cmd.env("HTTPS_PROXY", format!("http:127.0.0.1:{}", proxy.port()))
        .arg("--timeout")
        .arg("2");
    let result = cmd.output().expect("run statforge");
    assert_eq!(result.status.code(), Some(5));
    assert_eq!(
        first_line(&result.stderr),
        "ERROR NETWORK Invalid HTTPS_PROXY proxy URL. Use an HTTP or HTTPS proxy URL."
    );
    assert!(result.stdout.is_empty());
    assert!(!output.exists());
    assert_eq!(proxy.hits(), 0);
    assert_eq!(directory_entries(workspace.path()), 0);
}
#[test]
fn connect_rejections_are_proxy_auth_not_tls() {
    for response in [FORBIDDEN_RESPONSE, AUTH_REQUIRED_RESPONSE] {
        let proxy = MockProxy::start(response);
        let workspace = tempfile::tempdir().expect("tempdir");
        let output = workspace.path().join("card.svg");
        let mut cmd = command("stats", "certificate", &output);
        cmd.env("HTTPS_PROXY", proxy.url())
            .arg("--timeout")
            .arg("2");
        let result = cmd.output().expect("run statforge");
        let error = stderr(&result.stderr);
        assert_eq!(result.status.code(), Some(5));
        assert_eq!(
            first_line(&result.stderr),
            "ERROR NETWORK Cannot reach api.github.com via HTTPS_PROXY. Check proxy CONNECT permissions or authentication."
        );
        assert_eq!(error.lines().count(), 1);
        assert!(!error.contains("verified TLS"));
        assert!(result.stdout.is_empty());
        assert!(!output.exists());
        assert_eq!(directory_entries(workspace.path()), 0);
        assert!(proxy.hits() >= 1);
        let requests = proxy.requests();
        assert!(
            requests
                .iter()
                .any(|request| request.starts_with("CONNECT api.github.com:443"))
        );
    }
}
#[test]
fn proxy_connect_refusal_reports_proxy_host_check() {
    let port = free_port();
    // Premise probe: this scenario needs the OS to refuse the connection
    // immediately. Some runner images (GitHub Windows/macOS) silently drop
    // SYNs to closed loopback ports, so the connect hangs instead of
    // refusing; where the probe does not see ConnectionRefused the strict
    // message assertion cannot be staged and the scenario is skipped.
    let probe = std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        std::time::Duration::from_millis(500),
    );
    match probe {
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {}
        _ => return,
    }
    let workspace = tempfile::tempdir().expect("tempdir");
    let output = workspace.path().join("card.svg");
    let mut cmd = command("stats", "octocat", &output);
    cmd.env("HTTPS_PROXY", format!("http://127.0.0.1:{port}"))
        .arg("--timeout")
        .arg("2");
    let result = cmd.output().expect("run statforge");
    assert_eq!(result.status.code(), Some(5));
    assert_eq!(
        first_line(&result.stderr),
        "ERROR NETWORK Cannot reach proxy configured by HTTPS_PROXY. Check the proxy host, port and running service."
    );
    assert!(result.stdout.is_empty());
    assert!(!output.exists());
    assert_eq!(directory_entries(workspace.path()), 0);
}
#[test]
fn no_proxy_bypasses_configured_proxy() {
    let proxy = MockProxy::start(FORBIDDEN_RESPONSE);
    let workspace = tempfile::tempdir().expect("tempdir");
    let output = workspace.path().join("card.svg");
    let mut cmd = command("stats", "statforge-no-such-user-000", &output);
    cmd.env("HTTPS_PROXY", proxy.url())
        .env("NO_PROXY", "api.github.com")
        .arg("--timeout")
        .arg("1");
    let result = cmd.output().expect("run statforge");
    let code = result.status.code().expect("exit code");
    assert!(matches!(code, 3..=5), "unexpected exit code {code}");
    assert_eq!(proxy.hits(), 0);
    assert!(!output.exists());
    assert_eq!(directory_entries(workspace.path()), 0);
}
#[test]
fn token_is_not_leaked_on_proxy_failure() {
    let proxy = MockProxy::start(FORBIDDEN_RESPONSE);
    let workspace = tempfile::tempdir().expect("tempdir");
    let output = workspace.path().join("card.svg");
    let token = "ghp_THIS_IS_A_SECRET_TOKEN_1234567890";
    let mut cmd = command("stats", "octocat", &output);
    cmd.env("HTTPS_PROXY", proxy.url())
        .env("STATFORGE_TEST_TOKEN", token)
        .arg("--token-env")
        .arg("STATFORGE_TEST_TOKEN")
        .arg("--timeout")
        .arg("2");
    let result = cmd.output().expect("run statforge");
    let stdout = String::from_utf8_lossy(&result.stdout);
    let error = stderr(&result.stderr);
    assert_eq!(result.status.code(), Some(5));
    assert_eq!(
        first_line(&result.stderr),
        "ERROR NETWORK Cannot reach api.github.com via HTTPS_PROXY. Check proxy CONNECT permissions or authentication."
    );
    assert!(!stdout.contains(token));
    assert!(!error.contains(token));
    assert!(!output.exists());
    assert!(
        proxy
            .requests()
            .iter()
            .all(|request| !request.contains(token))
    );
}
#[test]
fn existing_output_is_not_replaced_before_network_access() {
    let proxy = MockProxy::start(FORBIDDEN_RESPONSE);
    let workspace = tempfile::tempdir().expect("tempdir");
    let output = workspace.path().join("card.svg");
    fs::write(&output, "keep").expect("seed output");
    let mut cmd = command("stats", "octocat", &output);
    cmd.env("HTTPS_PROXY", proxy.url())
        .arg("--timeout")
        .arg("2");
    let result = cmd.output().expect("run statforge");
    assert_eq!(result.status.code(), Some(2));
    assert!(
        first_line(&result.stderr).starts_with("ERROR ARGS output exists; pass --force to replace")
    );
    assert!(result.stdout.is_empty());
    assert_eq!(proxy.hits(), 0);
    assert_eq!(fs::read_to_string(&output).expect("read output"), "keep");
    assert_eq!(directory_entries(workspace.path()), 1);
}
#[test]
fn theme_errors_are_single_line_with_actual_input() {
    let workspace = tempfile::tempdir().expect("tempdir");
    let cli_output = workspace.path().join("cli.svg");
    let mut cli = command("stats", "octocat", &cli_output);
    cli.arg("--theme").arg("dark");
    let cli_result = cli.output().expect("run statforge");
    let cli_error = stderr(&cli_result.stderr);
    assert_eq!(cli_result.status.code(), Some(2));
    assert_eq!(
        first_line(&cli_result.stderr),
        "ERROR ARGS Invalid value 'dark' for '--theme <NAME>'. Try 'github_dark' or run 'statforge stats --help'."
    );
    assert_eq!(cli_error.lines().count(), 1);
    assert_eq!(cli_error.matches("--help").count(), 1);
    assert!(cli_result.stdout.is_empty());
    assert!(!cli_output.exists());
    let query_output = workspace.path().join("query.svg");
    let mut query = command("stats", "octocat", &query_output);
    query.arg("--query").arg("theme=dark");
    let query_result = query.output().expect("run statforge");
    let query_error = stderr(&query_result.stderr);
    assert_eq!(query_result.status.code(), Some(2));
    assert_eq!(
        first_line(&query_result.stderr),
        "ERROR ARGS Invalid theme 'dark'. Try 'github_dark' or run 'statforge --help'."
    );
    assert_eq!(query_error.lines().count(), 1);
    assert_eq!(query_error.matches("--help").count(), 1);
    assert!(query_error.contains("dark"));
    assert!(query_result.stdout.is_empty());
    assert!(!query_output.exists());
    assert_eq!(directory_entries(workspace.path()), 0);
}
