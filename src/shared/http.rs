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

/// Wrapper around `reqwest::Client` with auth defaults and typed error mapping.
#[derive(Debug, Clone)]
pub(crate) struct ApiClient {
    client: Client,
}

impl ApiClient {
    /// Production client: `https_only`, 10s connect / 30s request timeouts.
    #[expect(
        dead_code,
        reason = "former crate-private API retained after binary-only migration"
    )]
    pub(crate) fn new(token: Option<&str>) -> Result<Self> {
        ApiClientBuilder::new().token(token).build()
    }

    pub(crate) fn builder() -> ApiClientBuilder {
        ApiClientBuilder::new()
    }

    pub(crate) fn get(&self, url: impl AsRef<str>) -> ApiRequestBuilder {
        ApiRequestBuilder {
            builder: self.client.request(Method::GET, url.as_ref()),
        }
    }

    pub(crate) fn post(&self, url: impl AsRef<str>) -> ApiRequestBuilder {
        ApiRequestBuilder {
            builder: self.client.request(Method::POST, url.as_ref()),
        }
    }

    pub(crate) fn put(&self, url: impl AsRef<str>) -> ApiRequestBuilder {
        ApiRequestBuilder {
            builder: self.client.request(Method::PUT, url.as_ref()),
        }
    }

    pub(crate) fn delete(&self, url: impl AsRef<str>) -> ApiRequestBuilder {
        ApiRequestBuilder {
            builder: self.client.request(Method::DELETE, url.as_ref()),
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

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "former crate-private API retained after binary-only migration"
        )
    )]
    pub(crate) fn connect_timeout(mut self, connect_timeout: Duration) -> Self {
        self.connect_timeout = connect_timeout;
        self
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "former crate-private API retained after binary-only migration"
        )
    )]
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

    /// Set a request header.
    #[expect(
        dead_code,
        reason = "former crate-private API retained after binary-only migration"
    )]
    pub(crate) fn header(mut self, name: &str, value: &str) -> Result<Self> {
        let header_value = HeaderValue::from_str(value)
            .map_err(|err| Error::Usage(format!("invalid header value for {name}: {err}")))?;
        self.builder = self.builder.header(name, header_value);
        Ok(self)
    }

    /// Set a raw request body.
    #[expect(
        dead_code,
        reason = "former crate-private API retained after binary-only migration"
    )]
    pub(crate) fn body(mut self, body: impl Into<reqwest::Body>) -> Self {
        self.builder = self.builder.body(body);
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
    pub(crate) async fn send(self) -> Result<Response> {
        let resp = self.builder.send().await.map_err(map_reqwest_error)?;
        ensure_success(resp).await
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

    async fn spawn_http_server(
        status_line: &'static str,
        body: &'static str,
        hold: Option<Duration>,
    ) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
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
