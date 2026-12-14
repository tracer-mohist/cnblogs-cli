//! Shared helpers for deterministic loopback integration tests.
//!
//! Isolation rules (dsh-ci-test-reliability):
//! - never talk to real `cnblogs.com` hosts
//! - never call `std::env::set_var` / `remove_var` in this process
//! - each test owns `127.0.0.1:0` and a unique temp `HOME`
//! - cleanup aborts the listener task before the test returns

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers; failures abort the test"
)]

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) const OPENAPI_TOKEN: &str = "test-openapi-pat-secret";
pub(crate) const BLOG_APP: &str = "ada";

/// Unique per-test temp directory used as `HOME` for the child CLI.
pub(crate) fn temp_home() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "cnblogs-it-{}-{}-{}",
        std::process::id(),
        nanos,
        seq
    ));
    std::fs::create_dir_all(&dir).expect("create temp HOME");
    dir
}

pub(crate) fn remove_home(home: &Path) {
    drop(std::fs::remove_dir_all(home));
}

#[derive(Debug, Clone)]
pub(crate) struct CapturedRequest {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) headers: HashMap<String, String>,
    pub(crate) body: Vec<u8>,
}

impl CapturedRequest {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone)]
pub(crate) struct MockResponse {
    pub(crate) status: u16,
    pub(crate) content_type: String,
    pub(crate) body: Vec<u8>,
    /// When true, close the socket with no HTTP response (transport failure).
    pub(crate) drop_connection: bool,
}

impl MockResponse {
    pub(crate) fn json(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            status,
            content_type: "application/json; charset=utf-8".into(),
            body: body.as_ref().to_vec(),
            drop_connection: false,
        }
    }

    pub(crate) fn text(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            status,
            content_type: "text/plain; charset=utf-8".into(),
            body: body.as_ref().to_vec(),
            drop_connection: false,
        }
    }

    /// Simulate a transient transport failure (no bytes written).
    pub(crate) fn drop_connection() -> Self {
        Self {
            status: 0,
            content_type: String::new(),
            body: Vec::new(),
            drop_connection: true,
        }
    }
}

pub(crate) type RequestHandler = Arc<dyn Fn(&CapturedRequest) -> MockResponse + Send + Sync>;

pub(crate) struct LoopbackServer {
    pub(crate) openapi_base: String,
    pub(crate) write_api_base: String,
    requests: Arc<Mutex<Vec<CapturedRequest>>>,
    task: JoinHandle<()>,
}

impl LoopbackServer {
    /// Bind `127.0.0.1:0` on the current Tokio runtime and serve until aborted.
    pub(crate) async fn start(handler: RequestHandler) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback 127.0.0.1:0");
        let addr = listener.local_addr().expect("local_addr after bind");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let reqs = Arc::clone(&requests);
        let on_request = Arc::clone(&handler);

        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let Some(captured) = read_http_request(&mut stream).await else {
                    continue;
                };
                let response = on_request(&captured);
                {
                    let mut guard = reqs.lock().expect("requests lock");
                    guard.push(captured);
                }
                if response.drop_connection {
                    drop(stream.shutdown().await);
                    continue;
                }
                write_http_response(&mut stream, &response).await;
            }
        });

        Self {
            openapi_base: format!("http://{addr}/api"),
            write_api_base: format!("http://{addr}/write"),
            requests,
            task,
        }
    }

    pub(crate) fn request_count(&self) -> usize {
        self.requests.lock().expect("requests lock").len()
    }

    pub(crate) fn requests(&self) -> Vec<CapturedRequest> {
        self.requests.lock().expect("requests lock").clone()
    }

    pub(crate) async fn shutdown(self) {
        self.task.abort();
        drop(self.task.await);
    }
}

async fn read_http_request(stream: &mut tokio::net::TcpStream) -> Option<CapturedRequest> {
    let mut buf = Vec::new();
    let mut tmp = [0_u8; 8192];
    let header_end = loop {
        match stream.read(&mut tmp).await {
            Ok(0) | Err(_) => return None,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if let Some(idx) = find_header_end(&buf) {
                    break idx;
                }
                if buf.len() > 2 * 1024 * 1024 {
                    return None;
                }
            }
        }
    };
    let (header_bytes, rest) = buf.split_at(header_end);
    let header_text = String::from_utf8_lossy(header_bytes);
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_owned();
    let path = parts.next().unwrap_or("/").to_owned();
    let mut headers = HashMap::new();
    let mut content_length = 0_usize;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if let Some((raw_name, raw_value)) = line.split_once(':') {
            let header_name = raw_name.trim().to_owned();
            let header_value = raw_value.trim().to_owned();
            if header_name.eq_ignore_ascii_case("content-length") {
                content_length = header_value.parse().unwrap_or(0);
            }
            headers.insert(header_name, header_value);
        }
    }
    let mut body = rest.to_vec();
    while body.len() < content_length {
        match stream.read(&mut tmp).await {
            Ok(0) | Err(_) => break,
            Ok(n) => body.extend_from_slice(&tmp[..n]),
        }
    }
    if body.len() > content_length {
        body.truncate(content_length);
    }
    Some(CapturedRequest {
        method,
        path,
        headers,
        body,
    })
}

async fn write_http_response(stream: &mut tokio::net::TcpStream, response: &MockResponse) {
    let reason = status_reason(response.status);
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        response.status,
        reason,
        response.content_type,
        response.body.len()
    );
    drop(stream.write_all(head.as_bytes()).await);
    drop(stream.write_all(&response.body).await);
    drop(stream.shutdown().await);
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
}

fn status_reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Response",
    }
}

pub(crate) struct CliOutput {
    pub(crate) status: Option<i32>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
    /// Present when the command was built with [`CliCommand::retain_home`].
    pub(crate) home: Option<PathBuf>,
}

impl CliOutput {
    pub(crate) fn stdout_json(&self) -> serde_json::Value {
        serde_json::from_str(&self.stdout).unwrap_or_else(|err| {
            panic!(
                "stdout JSON parse failed: {err}; stdout={:?}; stderr={:?}",
                self.stdout, self.stderr
            )
        })
    }

    pub(crate) fn stderr_json(&self) -> serde_json::Value {
        serde_json::from_str(&self.stderr).unwrap_or_else(|err| {
            panic!(
                "stderr JSON parse failed: {err}; stdout={:?}; stderr={:?}",
                self.stdout, self.stderr
            )
        })
    }

    pub(crate) fn assert_no_secret_leak(&self) {
        let combined = format!("{}{}", self.stdout, self.stderr);
        assert!(!combined.contains(OPENAPI_TOKEN), "token leaked in output");
    }

    pub(crate) fn assert_no_secret_value(&self, secret: &str) {
        let combined = format!("{}{}", self.stdout, self.stderr);
        assert!(
            !combined.contains(secret),
            "secret leaked in output: {secret}"
        );
    }
}

pub(crate) struct CliCommand {
    args: Vec<String>,
    home: PathBuf,
    openapi_base: Option<String>,
    write_api_base: Option<String>,
    token: Option<String>,
    blog_app: Option<String>,
    stdin: Option<Vec<u8>>,
    seed_legacy_cache: bool,
    retain_home: bool,
}

impl CliCommand {
    pub(crate) fn new(args: &[&str]) -> Self {
        Self {
            args: args.iter().map(|s| (*s).to_owned()).collect(),
            home: temp_home(),
            openapi_base: None,
            write_api_base: None,
            token: Some(OPENAPI_TOKEN.to_owned()),
            blog_app: Some(BLOG_APP.to_owned()),
            stdin: None,
            seed_legacy_cache: false,
            retain_home: false,
        }
    }

    /// Reuse an existing temp `HOME` (for multi-step credential file checks).
    pub(crate) fn home(mut self, home: PathBuf) -> Self {
        self.home = home;
        self
    }

    /// Keep `HOME` after the process exits so callers can inspect credential files.
    pub(crate) fn retain_home(mut self) -> Self {
        self.retain_home = true;
        self
    }

    /// Override `CNBLOGS_TOKEN` for the child (or clear with [`Self::no_credentials`]).
    pub(crate) fn token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    pub(crate) fn openapi_base(mut self, base: impl Into<String>) -> Self {
        self.openapi_base = Some(base.into());
        self
    }

    pub(crate) fn write_api_base(mut self, base: impl Into<String>) -> Self {
        self.write_api_base = Some(base.into());
        self
    }

    pub(crate) fn no_credentials(mut self) -> Self {
        self.token = None;
        self.blog_app = None;
        self
    }

    /// Keep call sites that only need the `OpenAPI` token readable.
    pub(crate) fn openapi_only(self) -> Self {
        self
    }

    /// Write a credential file that includes unknown legacy keys.
    pub(crate) fn legacy_cache(mut self) -> Self {
        self.seed_legacy_cache = true;
        self.token = None;
        self
    }

    pub(crate) fn stdin_bytes(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        self.stdin = Some(bytes.into());
        self
    }

    pub(crate) fn stdin_str(self, s: &str) -> Self {
        self.stdin_bytes(s.as_bytes().to_vec())
    }

    pub(crate) async fn run(self) -> CliOutput {
        tokio::task::spawn_blocking(move || self.run_blocking())
            .await
            .expect("join cli spawn_blocking")
    }

    fn run_blocking(self) -> CliOutput {
        let bin = env!("CARGO_BIN_EXE_cnblogs");
        let mut cmd = Command::new(bin);
        cmd.args(&self.args)
            .env("HOME", &self.home)
            .env_remove("CNBLOGS_TOKEN")
            .env_remove("CNBLOGS_BLOG_APP")
            .env_remove("CNBLOGS_OPENAPI_BASE_URL")
            .env_remove("CNBLOGS_WRITE_API_BASE_URL");

        if self.seed_legacy_cache {
            let dir = self.home.join(".cnblogs");
            std::fs::create_dir_all(&dir).expect("legacy cache dir");
            std::fs::write(
                dir.join("token"),
                br#"{"id":1,"blog_id":2,"blog_app":"ada","username":"Ada","token":"file-token","legacy_token":"old-secret","legacy_username":"old-name"}"#,
            )
            .expect("legacy cache file");
        }

        if let Some(token) = &self.token {
            cmd.env("CNBLOGS_TOKEN", token);
        }
        if let Some(app) = &self.blog_app {
            cmd.env("CNBLOGS_BLOG_APP", app);
        }
        if let Some(base) = &self.openapi_base {
            cmd.env("CNBLOGS_OPENAPI_BASE_URL", base);
        }
        if let Some(base) = &self.write_api_base {
            cmd.env("CNBLOGS_WRITE_API_BASE_URL", base);
        }

        let output = if let Some(stdin) = &self.stdin {
            let mut child = cmd
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("spawn cnblogs");
            {
                let mut child_stdin = child.stdin.take().expect("stdin");
                child_stdin.write_all(stdin).expect("write stdin");
            }
            child.wait_with_output().expect("wait cnblogs")
        } else {
            cmd.output().expect("run cnblogs")
        };

        let home = if self.retain_home {
            Some(self.home.clone())
        } else {
            remove_home(&self.home);
            None
        };
        CliOutput {
            status: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            home,
        }
    }
}

pub(crate) fn user_info_json() -> String {
    serde_json::json!({
        "UserId": "guid-1",
        "SpaceUserID": 11,
        "AccountId": 22,
        "BlogId": 33,
        "DisplayName": "Ada",
        "Face": "",
        "Avatar": "",
        "Seniority": "1年",
        "BlogApp": BLOG_APP,
        "FollowingCount": 1,
        "FollowerCount": 2,
        "IsVip": false,
        "Joined": "2020-01-01"
    })
    .to_string()
}

pub(crate) fn post_list_json() -> String {
    serde_json::json!([{
        "Id": 7,
        "Title": "Hello",
        "Url": "https://example.test/p/7",
        "Description": "desc",
        "Author": "Ada",
        "BlogApp": BLOG_APP,
        "Avatar": "",
        "PostDate": "2026-01-22T18:35:49",
        "ViewCount": 1,
        "CommentCount": 0,
        "DiggCount": 0
    }])
    .to_string()
}

pub(crate) fn post_comments_json() -> String {
    serde_json::json!([{
        "Id": 9,
        "Body": "nice",
        "Author": "Bob",
        "AuthorUrl": "",
        "FaceUrl": "",
        "Floor": 1,
        "DateAdded": "2026-01-22T18:35:49"
    }])
    .to_string()
}

pub(crate) fn ing_created_json() -> String {
    serde_json::json!({
        "Id": 55,
        "Content": "hi",
        "IsPrivate": true,
        "IsLucky": false,
        "CommentCount": 0,
        "DateAdded": "2026-01-22T18:35:49",
        "UserAlias": BLOG_APP,
        "UserDisplayName": "Ada",
        "UserIconUrl": "",
        "UserId": 1,
        "UserGuid": "g",
        "SendFrom": 13,
        "Icons": ""
    })
    .to_string()
}

pub(crate) fn tiny_png_bytes() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8,
        0xCF, 0xC0, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x00, 0x05, 0xFE, 0x02, 0xFE, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}
