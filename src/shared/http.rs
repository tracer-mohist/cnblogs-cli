//! Shared HTTP client for Cnblogs API calls.
//!
//! This module is the **only** place that builds a `reqwest::Client`. Domain
//! `api` modules issue requests through [`ApiClient`].

use std::time::Duration;

use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use reqwest::{Client, ClientBuilder, Method, RequestBuilder, Response, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::shared::error::{Error, Result};

/// Default TCP connect timeout.
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Default total request timeout (overridable per request).
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Maximum attempts for idempotent GET requests on transient transport errors
/// (initial try plus retries).
pub(crate) const GET_TRANSPORT_MAX_ATTEMPTS: u32 = 3;

/// Base delay before the first GET transport retry; doubles each attempt.
const GET_TRANSPORT_RETRY_BASE: Duration = Duration::from_millis(100);

/// Wrapper around `reqwest::Client` with auth defaults and typed error mapping.
#[derive(Debug, Clone)]
pub(crate) struct ApiClient {
    client: Client,
}

impl ApiClient {
    pub(crate) fn builder() -> ApiClientBuilder {
        ApiClientBuilder::new()
    }

    pub(crate) fn get(&self, url: impl AsRef<str>) -> ApiRequestBuilder {
        ApiRequestBuilder {
            builder: self.client.request(Method::GET, url.as_ref()),
            retry_transport: true,
        }
    }

    pub(crate) fn post(&self, url: impl AsRef<str>) -> ApiRequestBuilder {
        ApiRequestBuilder {
            builder: self.client.request(Method::POST, url.as_ref()),
            retry_transport: false,
        }
    }

    pub(crate) fn put(&self, url: impl AsRef<str>) -> ApiRequestBuilder {
        ApiRequestBuilder {
            builder: self.client.request(Method::PUT, url.as_ref()),
            retry_transport: false,
        }
    }

    pub(crate) fn delete(&self, url: impl AsRef<str>) -> ApiRequestBuilder {
        ApiRequestBuilder {
            builder: self.client.request(Method::DELETE, url.as_ref()),
            retry_transport: false,
        }
    }
}

#[derive(Debug)]
pub(crate) struct ApiClientBuilder {
    token: Option<String>,
    https_only: bool,
    connect_timeout: Duration,
    request_timeout: Duration,
}

impl ApiClientBuilder {
    pub(crate) fn new() -> Self {
        Self {
            token: None,
            https_only: true,
            connect_timeout: CONNECT_TIMEOUT,
            request_timeout: REQUEST_TIMEOUT,
        }
    }

    pub(crate) fn token(mut self, token: Option<&str>) -> Self {
        self.token = token
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned);
        self
    }

    pub(crate) fn https_only(mut self, https_only: bool) -> Self {
        self.https_only = https_only;
        self
    }

    #[cfg(test)]
    pub(crate) fn connect_timeout(mut self, connect_timeout: Duration) -> Self {
        self.connect_timeout = connect_timeout;
        self
    }

    #[cfg(test)]
    pub(crate) fn request_timeout(mut self, request_timeout: Duration) -> Self {
        self.request_timeout = request_timeout;
        self
    }

    pub(crate) fn build(self) -> Result<ApiClient> {
        let mut headers = HeaderMap::new();
        if let Some(token) = &self.token {
            let value = format!("Bearer {token}");
            headers.insert(
                AUTHORIZATION,
                HeaderValue::from_str(&value)
                    .map_err(|err| Error::Auth(format!("invalid Authorization header: {err}")))?,
            );
            headers.insert("authorization-type", HeaderValue::from_static("pat"));
        }

        let client = ClientBuilder::new()
            .default_headers(headers)
            .connect_timeout(self.connect_timeout)
            .timeout(self.request_timeout)
            .https_only(self.https_only)
            .build()
            .map_err(map_reqwest_error)?;

        Ok(ApiClient { client })
    }
}

/// Fluent request builder that maps non-2xx and transport failures to [`Error`].
pub(crate) struct ApiRequestBuilder {
    builder: RequestBuilder,
    /// When true (GET only), retry transient transport failures with backoff.
    retry_transport: bool,
}

impl ApiRequestBuilder {
    pub(crate) fn query<T: Serialize + ?Sized>(mut self, query: &T) -> Self {
        self.builder = self.builder.query(query);
        self
    }

    pub(crate) fn json<T: Serialize + ?Sized>(mut self, json: &T) -> Self {
        self.builder = self.builder.json(json);
        self
    }

    /// Send `multipart/form-data` (image upload).
    pub(crate) fn multipart(mut self, form: reqwest::multipart::Form) -> Self {
        self.builder = self.builder.multipart(form);
        self
    }

    /// Override the client-level total request timeout for this call only.
    pub(crate) fn timeout(mut self, timeout: Duration) -> Self {
        self.builder = self.builder.timeout(timeout);
        self
    }

    /// Send and require 2xx; return the raw [`Response`].
    ///
    /// Idempotent GET requests retry transient transport failures up to
    /// [`GET_TRANSPORT_MAX_ATTEMPTS`] times. POST/PUT/DELETE are never retried.
    pub(crate) async fn send(self) -> Result<Response> {
        let Self {
            builder,
            retry_transport,
        } = self;

        if !retry_transport {
            return send_once(builder).await;
        }

        let max_attempts = GET_TRANSPORT_MAX_ATTEMPTS;
        let mut pending = Some(builder);
        let mut attempt = 0_u32;
        while let Some(current) = pending.take() {
            attempt += 1;
            let is_last = attempt >= max_attempts;
            let to_send = if is_last {
                current
            } else if let Some(clone) = current.try_clone() {
                pending = Some(current);
                clone
            } else {
                // Body cannot be cloned (streaming); fall back to a single try.
                current
            };

            match send_once(to_send).await {
                Ok(resp) => return Ok(resp),
                Err(err) if is_transient_transport(&err) && pending.is_some() => {
                    let delay = GET_TRANSPORT_RETRY_BASE.saturating_mul(1 << (attempt - 1));
                    tokio::time::sleep(delay).await;
                }
                Err(err) if is_transient_transport(&err) => {
                    return Err(Error::Io(format!(
                        "transport error after {attempt} attempts: {err}"
                    )));
                }
                Err(err) => return Err(err),
            }
        }

        Err(Error::Io(
            "transport error: retry loop ended without a result".into(),
        ))
    }

    /// Send, require 2xx, deserialize JSON body.
    pub(crate) async fn json_body<T: DeserializeOwned>(self) -> Result<T> {
        let resp = self.send().await?;
        resp.json::<T>().await.map_err(map_reqwest_error)
    }

    /// Send, require 2xx, return response text.
    pub(crate) async fn text(self) -> Result<String> {
        let resp = self.send().await?;
        resp.text().await.map_err(map_reqwest_error)
    }

    /// Send, require 2xx, return the HTTP status code (for write acknowledgements).
    pub(crate) async fn status(self) -> Result<u16> {
        let resp = self.send().await?;
        Ok(resp.status().as_u16())
    }
}

async fn send_once(builder: RequestBuilder) -> Result<Response> {
    let resp = builder.send().await.map_err(map_reqwest_error)?;
    ensure_success(resp).await
}

fn is_transient_transport(err: &Error) -> bool {
    matches!(err, Error::Io(_))
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "adapter for Result::map_err; ownership matches reqwest::Error"
)]
fn map_reqwest_error(err: reqwest::Error) -> Error {
    if err.is_decode() {
        return Error::Decode(err.to_string());
    }
    // Timeouts, connect failures, and other transport errors are network I/O (exit 6).
    Error::Io(err.to_string())
}

async fn ensure_success(resp: Response) -> Result<Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }

    let code = status.as_u16();
    let message = error_message(resp, status).await;
    match code {
        401 | 403 => Err(Error::Auth(message)),
        404 => Err(Error::NotFound(message)),
        _ => Err(Error::Api {
            message,
            status: Some(code),
        }),
    }
}

async fn error_message(resp: Response, status: StatusCode) -> String {
    let code = status.as_u16();
    let Ok(text) = resp.text().await else {
        return status_text(status, code);
    };

    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
        && let Some(message) = value
            .get("message")
            .or_else(|| value.get("Message"))
            .and_then(|v| v.as_str())
        && !message.is_empty()
    {
        return message.to_owned();
    }

    status_text(status, code)
}

fn status_text(status: StatusCode, code: u16) -> String {
    status
        .canonical_reason()
        .map_or_else(|| format!("HTTP {code}"), str::to_owned)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    async fn drain_request(stream: &mut tokio::net::TcpStream) {
        let mut buf = [0_u8; 8192];
        let mut total = Vec::new();
        // Drain request headers (stop at blank line).
        loop {
            if total.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
            let n = match stream.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            total.extend_from_slice(&buf[..n]);
            if total.len() > 64 * 1024 {
                break;
            }
        }
    }

    async fn spawn_http_server(
        status_line: &'static str,
        body: &'static str,
        hold: Option<Duration>,
    ) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            drain_request(&mut stream).await;

            if let Some(delay) = hold {
                tokio::time::sleep(delay).await;
                return;
            }

            let response = format!(
                "{status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            drop(stream.write_all(response.as_bytes()).await);
            drop(stream.shutdown().await);
        });

        format!("http://{addr}/")
    }

    /// Accept up to `drop_first` connections and close them with no response,
    /// then serve a successful JSON body once.
    async fn spawn_drop_then_ok(
        drop_first: usize,
        body: &'static str,
    ) -> (String, Arc<Mutex<usize>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(Mutex::new(0_usize));
        let counter = Arc::clone(&hits);

        tokio::spawn(async move {
            for i in 0..drop_first {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                *counter.lock().unwrap() = i + 1;
                drain_request(&mut stream).await;
                // Close without writing a response → client transport error.
                drop(stream.shutdown().await);
            }
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            *counter.lock().unwrap() = drop_first + 1;
            drain_request(&mut stream).await;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            drop(stream.write_all(response.as_bytes()).await);
            drop(stream.shutdown().await);
        });

        (format!("http://{addr}/"), hits)
    }

    /// Always drop the connection after reading the request (no HTTP response).
    async fn spawn_always_drop(max_accepts: usize) -> (String, Arc<Mutex<usize>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(Mutex::new(0_usize));
        let counter = Arc::clone(&hits);

        tokio::spawn(async move {
            for i in 0..max_accepts {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                *counter.lock().unwrap() = i + 1;
                drain_request(&mut stream).await;
                drop(stream.shutdown().await);
            }
        });

        (format!("http://{addr}/"), hits)
    }

    fn test_client(request_timeout: Duration) -> ApiClient {
        ApiClient::builder()
            .https_only(false)
            .request_timeout(request_timeout)
            .connect_timeout(Duration::from_secs(2))
            .build()
            .unwrap()
    }

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct SampleUser {
        display_name: String,
    }

    #[tokio::test]
    async fn success_200_json() {
        let base = spawn_http_server(
            "HTTP/1.1 200 OK",
            r#"{"DisplayName":"alice","SpaceUserId":1}"#,
            None,
        )
        .await;
        let client = test_client(Duration::from_secs(2));
        let sample: SampleUser = client.get(base).json_body().await.unwrap();
        assert_eq!(sample.display_name, "alice");
    }

    #[tokio::test]
    async fn maps_401_to_auth_with_message() {
        let base = spawn_http_server(
            "HTTP/1.1 401 Unauthorized",
            r#"{"Message":"bad token"}"#,
            None,
        )
        .await;
        let client = test_client(Duration::from_secs(2));
        let err = client.get(base).status().await.unwrap_err();
        match err {
            Error::Auth(message) => assert_eq!(message, "bad token"),
            other => panic!("expected Auth, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn maps_404_to_not_found() {
        let base = spawn_http_server("HTTP/1.1 404 Not Found", "{}", None).await;
        let client = test_client(Duration::from_secs(2));
        let err = client.get(base).status().await.unwrap_err();
        match err {
            Error::NotFound(message) => assert_eq!(message, "Not Found"),
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn maps_500_with_message_to_api() {
        let base = spawn_http_server(
            "HTTP/1.1 500 Internal Server Error",
            r#"{"message":"boom"}"#,
            None,
        )
        .await;
        let client = test_client(Duration::from_secs(2));
        let err = client.get(base).status().await.unwrap_err();
        match err {
            Error::Api {
                message,
                status: Some(500),
            } => assert_eq!(message, "boom"),
            other => panic!("expected Api 500, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn timeout_maps_to_io() {
        let base = spawn_http_server("HTTP/1.1 200 OK", "{}", Some(Duration::from_secs(5))).await;
        let client = test_client(Duration::from_millis(80));
        let err = client.get(base).status().await.unwrap_err();
        assert!(
            matches!(err, Error::Io(_)),
            "expected Io (timeout), got {err:?}"
        );
        assert_eq!(err.exit_code(), 6);
    }

    #[tokio::test]
    async fn per_request_timeout_override() {
        let base =
            spawn_http_server("HTTP/1.1 200 OK", "{}", Some(Duration::from_millis(80))).await;
        // Client default is generous; per-request timeout is short.
        let client = test_client(Duration::from_secs(5));
        let err = client
            .get(base)
            .timeout(Duration::from_millis(20))
            .status()
            .await
            .unwrap_err();
        assert!(matches!(err, Error::Io(_)));
    }

    #[tokio::test]
    async fn token_client_sends_bearer_and_authorization_type() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let captured = Arc::new(Mutex::new(String::new()));
        let slot = Arc::clone(&captured);
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = [0_u8; 4096];
            let n = stream.read(&mut buf).await.unwrap_or(0);
            *slot.lock().unwrap() = String::from_utf8_lossy(&buf[..n]).into_owned();
            let body = "{}";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            drop(stream.write_all(response.as_bytes()).await);
            drop(stream.shutdown().await);
        });

        let client = ApiClient::builder()
            .token(Some("pat-secret"))
            .https_only(false)
            .request_timeout(Duration::from_secs(2))
            .connect_timeout(Duration::from_secs(2))
            .build()
            .unwrap();
        let sample: serde_json::Value = client
            .get(format!("http://{addr}/probe"))
            .json_body()
            .await
            .unwrap();
        assert!(sample.is_object());
        let raw = captured.lock().unwrap().to_ascii_lowercase();
        assert!(
            raw.contains("authorization: bearer pat-secret"),
            "missing bearer header in {raw}"
        );
        assert!(
            raw.contains("authorization-type: pat"),
            "missing Authorization-Type in {raw}"
        );
    }

    #[tokio::test]
    async fn get_retries_transport_then_succeeds() {
        let (base, hits) =
            spawn_drop_then_ok(2, r#"{"DisplayName":"alice","SpaceUserId":1}"#).await;
        let client = test_client(Duration::from_secs(2));
        let sample: SampleUser = client.get(base).json_body().await.unwrap();
        assert_eq!(sample.display_name, "alice");
        assert_eq!(
            *hits.lock().unwrap(),
            3,
            "expected two dropped attempts then one success"
        );
    }

    #[tokio::test]
    async fn get_exhausted_transport_retries_reports_attempts() {
        let max_attempts = usize::try_from(GET_TRANSPORT_MAX_ATTEMPTS).unwrap();
        let (base, hits) = spawn_always_drop(max_attempts).await;
        let client = test_client(Duration::from_secs(2));
        let err = client.get(base).status().await.unwrap_err();
        let Error::Io(ref message) = err else {
            panic!("expected Io, got {err:?}");
        };
        assert!(
            message.contains("transport error"),
            "missing transport phrase: {message}"
        );
        assert!(
            message.contains(&format!("{GET_TRANSPORT_MAX_ATTEMPTS} attempts")),
            "missing attempt count: {message}"
        );
        assert_eq!(err.exit_code(), 6);
        assert_eq!(
            *hits.lock().unwrap(),
            max_attempts,
            "should exhaust all GET attempts"
        );
    }

    #[tokio::test]
    async fn post_does_not_retry_transport_failure() {
        let (base, hits) = spawn_always_drop(3).await;
        let client = test_client(Duration::from_secs(2));
        let err = client
            .post(&base)
            .json(&serde_json::json!({"x": 1}))
            .status()
            .await
            .unwrap_err();
        assert!(
            matches!(err, Error::Io(ref message) if !message.contains("after")),
            "POST must not wrap exhausted-retry wording: {err:?}"
        );
        assert_eq!(err.exit_code(), 6);
        // Give a brief moment in case a forbidden retry would have arrived.
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            *hits.lock().unwrap(),
            1,
            "POST must not retry after a transport failure"
        );
    }

    #[tokio::test]
    async fn get_does_not_retry_http_4xx() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(Mutex::new(0_usize));
        let counter = Arc::clone(&hits);
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            *counter.lock().unwrap() += 1;
            drain_request(&mut stream).await;
            let body = r#"{"Message":"bad token"}"#;
            let response = format!(
                "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            drop(stream.write_all(response.as_bytes()).await);
            drop(stream.shutdown().await);
            // A second accept would hang the test if the client retried; use a short deadline.
            drop(tokio::time::timeout(Duration::from_millis(80), listener.accept()).await);
        });

        let client = test_client(Duration::from_secs(2));
        let err = client
            .get(format!("http://{addr}/"))
            .status()
            .await
            .unwrap_err();
        assert!(matches!(err, Error::Auth(_)), "expected Auth, got {err:?}");
        assert_eq!(*hits.lock().unwrap(), 1);
    }

    #[test]
    fn production_builder_builds_with_token() {
        ApiClient::builder().token(Some("tok")).build().unwrap();
    }

    #[test]
    fn invalid_token_header_is_auth_error() {
        // Control character inside the token is rejected by HeaderValue.
        let err = ApiClient::builder()
            .token(Some("bad\ntoken"))
            .build()
            .unwrap_err();
        assert!(matches!(err, Error::Auth(_)));
    }
}
