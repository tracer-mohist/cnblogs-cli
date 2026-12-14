use std::fmt;

use crate::shared::config::{Cache, CacheDir, resolve_openapi_token};
use crate::shared::error::Result;
use crate::shared::http::ApiClient;
use crate::shared::output::Terminal;

#[derive(Debug)]
pub(crate) struct Context {
    pub(crate) terminal: Terminal,
    pub(crate) client: ApiClient,
    pub(crate) json: bool,
    pub(crate) cache: Cache,
    pub(crate) path: CacheDir,
}

impl Context {
    pub(crate) fn new() -> Result<Self> {
        let path = CacheDir::new()?;
        path.init()?;
        let buf = path.read()?;
        let cache = Cache::from_bytes(&buf).unwrap_or_default();
        let terminal = Terminal::new();
        let (token, _) = resolve_openapi_token(&cache);
        let client = build_openapi_client(token.as_deref())?;

        Ok(Self {
            terminal,
            client,
            json: false,
            cache,
            path,
        })
    }

    #[expect(
        dead_code,
        reason = "former crate-private API retained after binary-only migration"
    )]
    pub(crate) const fn set_json(&mut self, json: bool) {
        self.json = json;
    }

    #[expect(
        dead_code,
        reason = "former crate-private API retained after binary-only migration"
    )]
    pub(crate) fn print_message<T: fmt::Display>(&mut self, msg: T) -> Result<()> {
        self.terminal.writeln(msg)
    }

    /// Clear the credential file. Environment variables are not modified.
    pub(crate) fn clean(&self) -> Result<()> {
        let c = Cache::default();
        let buf = c.to_bytes()?;
        self.path.write(&buf)
    }

    /// Persist cache to `~/.cnblogs/token` (Unix mode `0600`).
    pub(crate) fn save_cache(&self, cache: &Cache) -> Result<()> {
        self.path.write(&cache.to_bytes()?)
    }

    /// Rebuild the `OpenAPI` client from the current effective token resolution.
    pub(crate) fn refresh_openapi_client(&mut self) -> Result<()> {
        let (token, _) = resolve_openapi_token(&self.cache);
        self.client = build_openapi_client(token.as_deref())?;
        Ok(())
    }
}

fn build_openapi_client(token: Option<&str>) -> Result<ApiClient> {
    ApiClient::builder()
        .token(token)
        .https_only(crate::shared::urls::https_only())
        .build()
}
