//! Resolved API base URLs.
//!
//! Defaults match production Cnblogs hosts. Integration tests override via
//! `CNBLOGS_OPENAPI_BASE_URL` / `CNBLOGS_WRITE_API_BASE_URL` (subprocess env
//! only; the binary never mutates process-global environment).

/// Default `OpenAPI` base (`…/api`).
pub(crate) const DEFAULT_OPENAPI: &str = "https://api.cnblogs.com/api";
/// Default write / blog-management API base.
pub(crate) const DEFAULT_WRITE_API: &str = "https://write.cnblogs.com/api";

/// Env override for the `OpenAPI` base URL (trailing slash stripped).
pub(crate) const ENV_OPENAPI_BASE_URL: &str = "CNBLOGS_OPENAPI_BASE_URL";
/// Env override for the write API base URL (trailing slash stripped).
pub(crate) const ENV_WRITE_API_BASE_URL: &str = "CNBLOGS_WRITE_API_BASE_URL";

pub(crate) const BLOG_BACKEND: &str = "https://i.cnblogs.com/api";
pub(crate) const OAUTH: &str = "https://oauth.cnblogs.com";
pub(crate) const BLOG_BACKEND_POST: &str = "https://i.cnblogs.com/api/potst";
pub(crate) const COMMENTS_PATH: &str = "comments";

/// Trim and strip a trailing `/`; empty input falls back to `default`.
pub(crate) fn normalize_base(raw: &str, default: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        default.to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn env_or_default(name: &str, default: &str) -> String {
    match std::env::var(name) {
        Ok(value) => normalize_base(&value, default),
        Err(_) => default.to_owned(),
    }
}

/// Resolved `OpenAPI` base (`DEFAULT_OPENAPI` or `CNBLOGS_OPENAPI_BASE_URL`).
pub(crate) fn openapi_base() -> String {
    env_or_default(ENV_OPENAPI_BASE_URL, DEFAULT_OPENAPI)
}

/// Resolved write API base (`DEFAULT_WRITE_API` or `CNBLOGS_WRITE_API_BASE_URL`).
pub(crate) fn write_api_base() -> String {
    env_or_default(ENV_WRITE_API_BASE_URL, DEFAULT_WRITE_API)
}

/// Join a path onto the write API base (`path` may omit the leading `/`).
pub(crate) fn write_url(path: &str) -> String {
    let base = write_api_base();
    let trimmed = path.trim_start_matches('/');
    format!("{base}/{trimmed}")
}

/// Whether the shared HTTP client should refuse cleartext (`https_only`).
///
/// False when either resolved base is `http://` so loopback integration tests
/// can speak plain HTTP without changing production defaults.
pub(crate) fn https_only() -> bool {
    openapi_base().starts_with("https://") && write_api_base().starts_with("https://")
}

pub(crate) fn user_url() -> String {
    format!("{}/users", openapi_base())
}

pub(crate) fn user_followers_url() -> String {
    format!("{}/followers", user_url())
}

pub(crate) fn user_following_url() -> String {
    format!("{}/following", user_url())
}

/// Status collection URL (trailing `/` preserved for path joins like `{id}`).
pub(crate) fn status_url() -> String {
    format!("{}/statuses/", openapi_base())
}

pub(crate) fn post_prefix() -> String {
    format!("{}/blogs", openapi_base())
}

pub(crate) fn blog_post_prefix() -> String {
    format!("{}/blogposts", openapi_base())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_base_strips_slash_and_empty() {
        assert_eq!(
            normalize_base("http://127.0.0.1:9/api/", DEFAULT_OPENAPI),
            "http://127.0.0.1:9/api"
        );
        assert_eq!(normalize_base("  ", DEFAULT_OPENAPI), DEFAULT_OPENAPI);
        assert_eq!(normalize_base("", DEFAULT_WRITE_API), DEFAULT_WRITE_API);
    }

    #[test]
    fn defaults_are_https_production_hosts() {
        // Without overrides in this process, resolvers return production defaults.
        // Integration tests set overrides only on the `cnblogs` child process.
        assert!(DEFAULT_OPENAPI.starts_with("https://"));
        assert!(DEFAULT_WRITE_API.starts_with("https://"));
        assert_eq!(openapi_base(), DEFAULT_OPENAPI);
        assert_eq!(write_api_base(), DEFAULT_WRITE_API);
        assert_eq!(write_url("posts/1"), format!("{DEFAULT_WRITE_API}/posts/1"));
        assert!(https_only());
    }

    #[test]
    fn derived_paths_join_default_openapi() {
        assert_eq!(user_url(), format!("{DEFAULT_OPENAPI}/users"));
        assert_eq!(status_url(), format!("{DEFAULT_OPENAPI}/statuses/"));
        assert_eq!(post_prefix(), format!("{DEFAULT_OPENAPI}/blogs"));
        assert_eq!(blog_post_prefix(), format!("{DEFAULT_OPENAPI}/blogposts"));
    }
}
