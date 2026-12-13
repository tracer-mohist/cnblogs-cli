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
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) const OPENAPI_TOKEN: &str = "test-openapi-pat-secret";
pub(crate) const METAWEBLOG_TOKEN: &str = "test-metaweblog-secret";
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
    pub(crate) fn body_utf8(&self) -> &str {
        std::str::from_utf8(&self.body).unwrap_or("")
    }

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
}

impl MockResponse {
    pub(crate) fn json(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            status,
            content_type: "application/json; charset=utf-8".into(),
            body: body.as_ref().to_vec(),
        }
    }

    pub(crate) fn xml(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            status,
            content_type: "text/xml; charset=utf-8".into(),
            body: body.as_ref().to_vec(),
        }
    }

    pub(crate) fn text(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            status,
            content_type: "text/plain; charset=utf-8".into(),
            body: body.as_ref().to_vec(),
        }
    }
}

pub(crate) type RequestHandler = Arc<dyn Fn(&CapturedRequest) -> MockResponse + Send + Sync>;

pub(crate) struct LoopbackServer {
    pub(crate) openapi_base: String,
    pub(crate) metaweblog_base: String,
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
                write_http_response(&mut stream, &response).await;
            }
        });

        Self {
            openapi_base: format!("http://{addr}/api"),
            metaweblog_base: format!("http://{addr}/metaweblog"),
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
    pub(crate) raw: Output,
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
        assert!(
            !combined.contains(OPENAPI_TOKEN),
            "OpenAPI token leaked in output"
        );
        assert!(
            !combined.contains(METAWEBLOG_TOKEN),
            "MetaWeblog token leaked in output"
        );
    }
}

pub(crate) struct CliCommand {
    args: Vec<String>,
    home: PathBuf,
    openapi_base: Option<String>,
    metaweblog_base: Option<String>,
    token: Option<String>,
    metaweblog_token: Option<String>,
    metaweblog_username: Option<String>,
    blog_app: Option<String>,
    stdin: Option<Vec<u8>>,
}

impl CliCommand {
    pub(crate) fn new(args: &[&str]) -> Self {
        Self {
            args: args.iter().map(|s| (*s).to_owned()).collect(),
            home: temp_home(),
            openapi_base: None,
            metaweblog_base: None,
            token: Some(OPENAPI_TOKEN.to_owned()),
            metaweblog_token: Some(METAWEBLOG_TOKEN.to_owned()),
            metaweblog_username: None,
            blog_app: Some(BLOG_APP.to_owned()),
            stdin: None,
        }
    }

    pub(crate) fn metaweblog_username(mut self, name: impl Into<String>) -> Self {
        self.metaweblog_username = Some(name.into());
        self
    }

    pub(crate) fn openapi_base(mut self, base: impl Into<String>) -> Self {
        self.openapi_base = Some(base.into());
        self
    }

    pub(crate) fn metaweblog_base(mut self, base: impl Into<String>) -> Self {
        self.metaweblog_base = Some(base.into());
        self
    }

    pub(crate) fn no_credentials(mut self) -> Self {
        self.token = None;
        self.metaweblog_token = None;
        self.blog_app = None;
        self
    }

    pub(crate) fn openapi_only(mut self) -> Self {
        self.metaweblog_token = None;
        self
    }

    pub(crate) fn metaweblog_only(mut self) -> Self {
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
            .env_remove("CNBLOGS_METAWEBLOG_TOKEN")
            .env_remove("CNBLOGS_METAWEBLOG_USERNAME")
            .env_remove("CNBLOGS_BLOG_APP")
            .env_remove("CNBLOGS_OPENAPI_BASE_URL")
            .env_remove("CNBLOGS_METAWEBLOG_BASE_URL");

        if let Some(token) = &self.token {
            cmd.env("CNBLOGS_TOKEN", token);
        }
        if let Some(token) = &self.metaweblog_token {
            cmd.env("CNBLOGS_METAWEBLOG_TOKEN", token);
        }
        if let Some(name) = &self.metaweblog_username {
            cmd.env("CNBLOGS_METAWEBLOG_USERNAME", name);
        }
        if let Some(app) = &self.blog_app {
            cmd.env("CNBLOGS_BLOG_APP", app);
        }
        if let Some(base) = &self.openapi_base {
            cmd.env("CNBLOGS_OPENAPI_BASE_URL", base);
        }
        if let Some(base) = &self.metaweblog_base {
            cmd.env("CNBLOGS_METAWEBLOG_BASE_URL", base);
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

        let result = CliOutput {
            status: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            raw: output,
        };
        remove_home(&self.home);
        result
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

pub(crate) fn xml_ok_string(value: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><methodResponse><params><param><value><string>{value}</string></value></param></params></methodResponse>"#
    )
}

pub(crate) fn xml_ok_array_of_posts() -> String {
    r#"<?xml version="1.0"?><methodResponse><params><param><value><array><data><value><struct>
<member><name>postid</name><value><string>42</string></value></member>
<member><name>title</name><value><string>Draft</string></value></member>
<member><name>description</name><value><string># Hi</string></value></member>
<member><name>categories</name><value><array><data>
<value><string>[Markdown]</string></value>
<value><string>Rust</string></value>
</data></array></value></member>
<member><name>mt_keywords</name><value><string>cli</string></value></member>
<member><name>dateCreated</name><value><dateTime.iso8601>20260122T18:35:49</dateTime.iso8601></value></member>
<member><name>link</name><value><string>https://example.test/p/42</string></value></member>
<member><name>post_status</name><value><string>draft</string></value></member>
</struct></value></data></array></value></param></params></methodResponse>"#
        .into()
}

pub(crate) fn xml_ok_get_post() -> String {
    r#"<?xml version="1.0"?><methodResponse><params><param><value><struct>
<member><name>postid</name><value><string>42</string></value></member>
<member><name>title</name><value><string>Full</string></value></member>
<member><name>description</name><value><string># Body</string></value></member>
<member><name>categories</name><value><array><data>
<value><string>[Markdown]</string></value>
</data></array></value></member>
<member><name>mt_keywords</name><value><string>tag</string></value></member>
<member><name>dateCreated</name><value><dateTime.iso8601>20260122T18:35:49</dateTime.iso8601></value></member>
<member><name>link</name><value><string>https://example.test/p/42</string></value></member>
<member><name>post_status</name><value><string>publish</string></value></member>
</struct></value></param></params></methodResponse>"#
        .into()
}

pub(crate) fn xml_ok_categories() -> String {
    r#"<?xml version="1.0"?><methodResponse><params><param><value><array><data>
<value><struct>
<member><name>title</name><value><string>Rust</string></value></member>
<member><name>categoryid</name><value><string>3</string></value></member>
<member><name>description</name><value><string>Rust</string></value></member>
</struct></value>
<value><struct>
<member><name>title</name><value><string>[Markdown]</string></value></member>
<member><name>categoryid</name><value><string>1</string></value></member>
</struct></value>
</data></array></value></param></params></methodResponse>"#
        .into()
}

pub(crate) fn xml_ok_media_url() -> String {
    r#"<?xml version="1.0"?><methodResponse><params><param><value><struct>
<member><name>url</name><value><string>https://img.example/x.png</string></value></member>
</struct></value></param></params></methodResponse>"#
        .into()
}

pub(crate) fn xml_fault(code: i32, message: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><methodResponse><fault><value><struct>
<member><name>faultCode</name><value><int>{code}</int></value></member>
<member><name>faultString</name><value><string>{message}</string></value></member>
</struct></value></fault></methodResponse>"#
    )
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
