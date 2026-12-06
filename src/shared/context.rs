use core::time;
use std::fmt;

use reqwest::{
    Client, ClientBuilder,
    header::{self, HeaderMap},
};

use crate::shared::config::{Cache, CacheDir};
use crate::shared::error::{Error, Result};
use crate::shared::output::Terminal;

#[derive(Debug)]
pub(crate) struct Context {
    pub(crate) terminal: Terminal,
    pub(crate) client: Client,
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
        let mut headers = HeaderMap::new();

        if !cache.token.is_empty() {
            let header_value = format!("Bearer {}", cache.token);
            headers.append(
                header::AUTHORIZATION,
                header_value
                    .parse()
                    .map_err(|err| Error::Auth(format!("invalid Authorization header: {err}")))?,
            );
            headers.append(
                "authorization-type",
                "pat".parse().map_err(|err| {
                    Error::Auth(format!("invalid authorization-type header: {err}"))
                })?,
            );
        }

        let client = ClientBuilder::new()
            .default_headers(headers)
            .connect_timeout(time::Duration::from_secs(10))
            .https_only(true)
            .build()
            .map_err(|err| Error::from(anyhow::Error::from(err)))?;

        Ok(Self {
            terminal,
            client,
            json: false,
            cache,
            path,
        })
    }

    pub(crate) const fn set_json(&mut self, json: bool) {
        self.json = json;
    }

    pub(crate) fn print_message<T: fmt::Display>(&mut self, msg: T) -> Result<()> {
        self.terminal.writeln(msg)
    }

    /// 清空缓存信息
    pub(crate) fn clean(&self) -> Result<()> {
        let c = Cache::default();
        let buf = c.to_bytes()?;
        self.path.write(&buf)
    }

    /// 保存之缓存文件
    pub(crate) fn save_cache(&self, cache: &Cache) -> Result<()> {
        self.path.write(&cache.to_bytes()?)
    }
}
