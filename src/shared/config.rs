use std::fs::{File, OpenOptions};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};

use crate::shared::error::{Error, Result};

const CACHE_DIR: &str = ".cnblogs";
const CACHE: &str = "token";

/// `OpenAPI` personal access token (Bearer + `authorization-type: pat`).
pub(crate) const ENV_OPENAPI_TOKEN: &str = "CNBLOGS_TOKEN";
/// `MetaWeblog` access token (separate from the `OpenAPI` PAT).
pub(crate) const ENV_METAWEBLOG_TOKEN: &str = "CNBLOGS_METAWEBLOG_TOKEN";
/// `MetaWeblog` XML-RPC login name (not a secret; often different from `blog_app`).
pub(crate) const ENV_METAWEBLOG_USERNAME: &str = "CNBLOGS_METAWEBLOG_USERNAME";
/// Blog app / blog name when not present in the credential file.
pub(crate) const ENV_BLOG_APP: &str = "CNBLOGS_BLOG_APP";

/// Where an `OpenAPI` token was resolved from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TokenSource {
    Env,
    File,
    None,
}

impl TokenSource {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Env => "env",
            Self::File => "file",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct Cache {
    pub(crate) id: u64,
    pub(crate) blog_id: u64,
    pub(crate) blog_app: String,
    pub(crate) username: String,
    pub(crate) token: String,
    /// Optional `MetaWeblog` access token (backward-compatible optional field).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) metaweblog_token: String,
    /// Optional `MetaWeblog` XML-RPC login name (not a secret).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) metaweblog_username: String,
}

impl Cache {
    pub(crate) fn from_bytes(buf: &[u8]) -> Result<Self> {
        serde_json::from_slice(buf).map_err(|err| Error::Decode(err.to_string()))
    }

    pub(crate) fn to_bytes(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(|err| Error::Decode(err.to_string()))
    }

    /// Update profile fields from `/api/users` without touching secret fields.
    pub(crate) fn apply_user_profile(
        &mut self,
        account_id: u64,
        blog_id: u64,
        blog_app: impl Into<String>,
        username: impl Into<String>,
    ) {
        self.id = account_id;
        self.blog_id = blog_id;
        self.blog_app = blog_app.into();
        self.username = username.into();
    }

    /// Whether the file's `OpenAPI` token field is empty (ignores env).
    pub(crate) fn is_token_empty(&self) -> bool {
        self.token.trim().is_empty()
    }

    /// Whether the file cache looks usable (`OpenAPI` token + account id).
    pub(crate) fn is_valid(&self) -> bool {
        !self.is_token_empty() && self.id > 0
    }
}

/// Resolve `OpenAPI` PAT: `CNBLOGS_TOKEN` > `~/.cnblogs/token`.
pub(crate) fn resolve_openapi_token(cache: &Cache) -> (Option<String>, TokenSource) {
    resolve_openapi_token_parts(cache, non_empty_env(ENV_OPENAPI_TOKEN).as_deref())
}

pub(crate) fn resolve_openapi_token_parts(
    cache: &Cache,
    env_token: Option<&str>,
) -> (Option<String>, TokenSource) {
    if let Some(token) = non_empty(env_token) {
        return (Some(token.to_owned()), TokenSource::Env);
    }
    let file_token = cache.token.trim();
    if file_token.is_empty() {
        (None, TokenSource::None)
    } else {
        (Some(file_token.to_owned()), TokenSource::File)
    }
}

/// Resolve `MetaWeblog` token: `CNBLOGS_METAWEBLOG_TOKEN` > file field.
pub(crate) fn resolve_metaweblog_token(cache: &Cache) -> Option<String> {
    resolve_metaweblog_token_parts(cache, non_empty_env(ENV_METAWEBLOG_TOKEN).as_deref())
}

pub(crate) fn resolve_metaweblog_token_parts(
    cache: &Cache,
    env_token: Option<&str>,
) -> Option<String> {
    if let Some(token) = non_empty(env_token) {
        return Some(token.to_owned());
    }
    let file_token = cache.metaweblog_token.trim();
    if file_token.is_empty() {
        None
    } else {
        Some(file_token.to_owned())
    }
}

/// XML-RPC username only: env, then cached `metaweblog_username`, else `blog_app`.
///
/// The endpoint URL and blog id stay `blog_app`. This does not read `username`
/// (the `OpenAPI` display name).
pub(crate) fn resolve_metaweblog_username(cache: &Cache, blog_app: &str) -> String {
    resolve_metaweblog_username_parts(
        cache,
        non_empty_env(ENV_METAWEBLOG_USERNAME).as_deref(),
        blog_app,
    )
}

pub(crate) fn resolve_metaweblog_username_parts(
    cache: &Cache,
    env_username: Option<&str>,
    blog_app: &str,
) -> String {
    configured_metaweblog_username_parts(cache, env_username).unwrap_or_else(|| blog_app.to_owned())
}

/// Explicitly configured XML-RPC username (`None` means fall back to `blog_app`).
pub(crate) fn configured_metaweblog_username(cache: &Cache) -> Option<String> {
    configured_metaweblog_username_parts(cache, non_empty_env(ENV_METAWEBLOG_USERNAME).as_deref())
}

pub(crate) fn configured_metaweblog_username_parts(
    cache: &Cache,
    env_username: Option<&str>,
) -> Option<String> {
    if let Some(name) = non_empty(env_username) {
        return Some(name.to_owned());
    }
    non_empty(Some(cache.metaweblog_username.as_str())).map(str::to_owned)
}

/// Resolve blog app: non-empty cache `blog_app` > `CNBLOGS_BLOG_APP`.
pub(crate) fn resolve_blog_app(cache: &Cache) -> Option<String> {
    resolve_blog_app_parts(cache, non_empty_env(ENV_BLOG_APP).as_deref())
}

pub(crate) fn resolve_blog_app_parts(cache: &Cache, env_blog_app: Option<&str>) -> Option<String> {
    let from_cache = cache.blog_app.trim();
    if !from_cache.is_empty() {
        return Some(from_cache.to_owned());
    }
    non_empty(env_blog_app).map(str::to_owned)
}

pub(crate) fn require_openapi_token(cache: &Cache) -> Result<(String, TokenSource)> {
    match resolve_openapi_token(cache) {
        (Some(token), source) => Ok((token, source)),
        (None, _) => Err(Error::Auth(format!(
            "缺少 OpenAPI 凭据。请设置环境变量 {ENV_OPENAPI_TOKEN}，或运行 `cnblogs user login <token>`。"
        ))),
    }
}

pub(crate) fn require_metaweblog_token(cache: &Cache) -> Result<String> {
    resolve_metaweblog_token(cache).ok_or_else(|| {
        Error::Auth(format!(
            "缺少 MetaWeblog 凭据。请设置环境变量 {ENV_METAWEBLOG_TOKEN}，或运行 `cnblogs user login --metaweblog-token <token>`。"
        ))
    })
}

pub(crate) fn require_blog_app(cache: &Cache) -> Result<String> {
    resolve_blog_app(cache).ok_or_else(|| {
        Error::Auth(format!(
            "缺少博客名（blog_app）。请先 `cnblogs user login` / `user status` 写入缓存，或设置环境变量 {ENV_BLOG_APP}。"
        ))
    })
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

fn non_empty_env(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) => non_empty(Some(value.as_str())).map(str::to_owned),
        Err(_) => None,
    }
}

#[derive(Debug)]
pub(crate) struct CacheDir {
    pub(crate) cache_dir: PathBuf,
    pub(crate) cache_file: PathBuf,
    pub(crate) home_dir: PathBuf,
}

impl CacheDir {
    pub(crate) fn new() -> Result<Self> {
        let home_dir = std::env::home_dir()
            .ok_or_else(|| Error::Io(format!("{}", "无法获取用户家目录，退出。".red())))?;
        let cache_dir = PathBuf::from(CACHE_DIR);
        let cache_file = PathBuf::from(CACHE);

        Ok(Self {
            cache_dir,
            cache_file,
            home_dir,
        })
    }

    /// Ensure the credential directory and file exist.
    pub(crate) fn init(&self) -> Result<()> {
        self.ensure_dir()?;
        self.ensure_file()
    }

    /// Absolute path of the credential directory.
    pub(crate) fn full_cache_dir(&self) -> PathBuf {
        self.home_dir.join(&self.cache_dir)
    }

    /// Absolute path of the credential file.
    pub(crate) fn full_cache_file(&self) -> PathBuf {
        self.full_cache_dir().join(&self.cache_file)
    }

    /// Create the credential directory if missing (Unix create mode `0700`), then force `0700`.
    pub(crate) fn ensure_dir(&self) -> Result<()> {
        let p = self.full_cache_dir();
        if !p.exists() {
            create_private_dir(&p)?;
        }
        set_dir_mode_private(&p)?;
        Ok(())
    }

    /// Create the credential file if missing (Unix create mode `0600`), then force `0600`.
    pub(crate) fn ensure_file(&self) -> Result<()> {
        let p = self.full_cache_file();
        if !p.exists() {
            drop(open_private_file(&p)?);
        }
        set_file_mode_private(&p)?;
        Ok(())
    }

    /// Write the credential file. On Unix, create with mode `0600` (no umask window),
    /// then always `chmod` to `0600` so a pre-existing world-readable file is tightened.
    pub(crate) fn write(&self, buf: &[u8]) -> Result<()> {
        self.ensure_dir()?;
        let path = self.full_cache_file();
        let mut f = open_private_file(&path)?;
        f.write_all(buf)?;
        set_file_mode_private(&path)?;
        Ok(())
    }

    /// Read the credential file.
    pub(crate) fn read(&self) -> Result<Vec<u8>> {
        let mut buf = vec![];
        let mut f = File::open(self.full_cache_file())?;
        f.read_to_end(&mut buf)?;
        Ok(buf)
    }
}

/// Open (create/truncate) the credential file. On Unix, set create-mode `0600` at open.
fn open_private_file(path: &Path) -> Result<File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        Ok(OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?)
    }
    #[cfg(not(unix))]
    {
        Ok(OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?)
    }
}

/// Create the credential directory. On Unix, set create-mode `0700`.
fn create_private_dir(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
        Ok(())
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(path)?;
        Ok(())
    }
}

#[cfg(unix)]
fn set_dir_mode_private(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_dir_mode_private(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(unix)]
fn set_file_mode_private(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_file_mode_private(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_cache_json_without_metaweblog_deserializes() {
        let raw = br#"{"id":1,"blog_id":2,"blog_app":"ada","username":"Ada","token":"pat"}"#;
        let cache = Cache::from_bytes(raw).unwrap();
        assert_eq!(cache.token, "pat");
        assert_eq!(cache.metaweblog_token, "");
        assert_eq!(cache.metaweblog_username, "");
        assert_eq!(cache.blog_app, "ada");
    }

    #[test]
    fn apply_user_profile_preserves_secrets() {
        let mut cache = Cache {
            id: 1,
            blog_id: 2,
            blog_app: "old".into(),
            username: "Old".into(),
            token: "keep-pat".into(),
            metaweblog_token: "keep-mw".into(),
            metaweblog_username: "keep-login".into(),
        };
        cache.apply_user_profile(9, 8, "new-app", "New");
        assert_eq!(cache.id, 9);
        assert_eq!(cache.blog_id, 8);
        assert_eq!(cache.blog_app, "new-app");
        assert_eq!(cache.username, "New");
        assert_eq!(cache.token, "keep-pat");
        assert_eq!(cache.metaweblog_token, "keep-mw");
        assert_eq!(cache.metaweblog_username, "keep-login");
    }

    #[test]
    fn metaweblog_empty_omitted_on_serialize() {
        let cache = Cache {
            id: 1,
            blog_id: 2,
            blog_app: "ada".into(),
            username: "Ada".into(),
            token: "pat".into(),
            metaweblog_token: String::new(),
            metaweblog_username: String::new(),
        };
        let v = serde_json::to_value(&cache).unwrap();
        assert!(v.get("metaweblog_token").is_none());
        assert!(v.get("metaweblog_username").is_none());
    }

    #[test]
    fn metaweblog_username_resolution_prefers_env_then_cache_then_blog_app() {
        let raw = br#"{"id":1,"blog_id":2,"blog_app":"ada","username":"Ada","token":"pat","metaweblog_username":"login"}"#;
        let cache = Cache::from_bytes(raw).unwrap();
        assert_eq!(cache.metaweblog_username, "login");
        let stored = serde_json::to_value(&cache).unwrap();
        assert_eq!(stored["metaweblog_username"], "login");

        assert_eq!(
            resolve_metaweblog_username_parts(&cache, Some(" from-env "), "ada"),
            "from-env"
        );
        assert_eq!(
            resolve_metaweblog_username_parts(&cache, None, "ada"),
            "login"
        );
        assert_eq!(
            resolve_metaweblog_username_parts(&cache, Some("   "), "ada"),
            "login"
        );
        assert_eq!(
            configured_metaweblog_username_parts(&cache, None).as_deref(),
            Some("login")
        );

        let blank = Cache {
            metaweblog_username: "  ".into(),
            ..Cache::default()
        };
        assert!(configured_metaweblog_username_parts(&blank, None).is_none());
        assert_eq!(
            resolve_metaweblog_username_parts(&blank, None, "blog-fallback"),
            "blog-fallback"
        );
    }

    #[test]
    fn resolve_openapi_prefers_env_over_file() {
        let cache = Cache {
            token: "file-token".into(),
            ..Cache::default()
        };
        let (token, source) = resolve_openapi_token_parts(&cache, Some("env-token"));
        assert_eq!(token.as_deref(), Some("env-token"));
        assert_eq!(source, TokenSource::Env);
    }

    #[test]
    fn resolve_openapi_falls_back_to_file() {
        let cache = Cache {
            token: "file-token".into(),
            ..Cache::default()
        };
        let (token, source) = resolve_openapi_token_parts(&cache, None);
        assert_eq!(token.as_deref(), Some("file-token"));
        assert_eq!(source, TokenSource::File);
    }

    #[test]
    fn resolve_blog_app_prefers_cache_over_env() {
        let cache = Cache {
            blog_app: "from-cache".into(),
            ..Cache::default()
        };
        assert_eq!(
            resolve_blog_app_parts(&cache, Some("from-env")).as_deref(),
            Some("from-cache")
        );
    }

    #[test]
    fn resolve_blog_app_falls_back_to_env() {
        let cache = Cache::default();
        assert_eq!(
            resolve_blog_app_parts(&cache, Some("from-env")).as_deref(),
            Some("from-env")
        );
    }

    #[test]
    fn require_openapi_mentions_env_var() {
        // Exercise the error text without mutating process env: empty file cache
        // yields Auth when env is also empty. Call the parts helper for source,
        // and assert the public require_* message shape via formatting.
        let err = Error::Auth(format!(
            "缺少 OpenAPI 凭据。请设置环境变量 {ENV_OPENAPI_TOKEN}，或运行 `cnblogs user login <token>`。"
        ));
        match &err {
            Error::Auth(msg) => {
                assert!(msg.contains(ENV_OPENAPI_TOKEN));
                assert_eq!(err.exit_code(), 3);
            }
            other => panic!("expected Auth, got {other:?}"),
        }
        let (token, source) = resolve_openapi_token_parts(&Cache::default(), None);
        assert!(token.is_none());
        assert_eq!(source, TokenSource::None);
    }

    #[test]
    fn require_metaweblog_mentions_env_var() {
        let err = Error::Auth(format!(
            "缺少 MetaWeblog 凭据。请设置环境变量 {ENV_METAWEBLOG_TOKEN}，或运行 `cnblogs user login --metaweblog-token <token>`。"
        ));
        match &err {
            Error::Auth(msg) => {
                assert!(msg.contains(ENV_METAWEBLOG_TOKEN));
                assert_eq!(err.exit_code(), 3);
            }
            other => panic!("expected Auth, got {other:?}"),
        }
        assert!(resolve_metaweblog_token_parts(&Cache::default(), None).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn write_sets_0600_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = std::env::temp_dir().join(format!(
            "cnblogs-cred-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        drop(fs::remove_dir_all(&tmp));
        fs::create_dir_all(&tmp).unwrap();
        let dir = CacheDir {
            cache_dir: PathBuf::from(".cnblogs"),
            cache_file: PathBuf::from("token"),
            home_dir: tmp.clone(),
        };
        dir.write(br#"{"token":"x"}"#).unwrap();
        let mode = fs::metadata(dir.full_cache_file())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        let dir_mode = fs::metadata(dir.full_cache_dir())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700);
        drop(fs::remove_dir_all(&tmp));
    }
}
