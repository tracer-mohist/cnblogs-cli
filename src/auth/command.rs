//! Auth / user subcommands.

use clap::{Args, Subcommand, builder::NonEmptyStringValueParser};

#[derive(Debug, Args)]
pub(crate) struct UserCommand {
    #[clap(subcommand)]
    pub(crate) commands: UserAction,
}

/// Login, status, logout, token display, and follow lists.
#[derive(Debug, Subcommand)]
pub(crate) enum UserAction {
    /// List followers
    Follower(FollowArg),
    /// List following
    Following(FollowArg),
    /// Login: write an `OpenAPI` PAT, `MetaWeblog` token, and/or username.
    ///
    /// `OpenAPI`: `cnblogs user login <PAT>`
    /// `MetaWeblog` token: `cnblogs user login --metaweblog-token <TOKEN>`
    /// `MetaWeblog` username: `cnblogs user login --metaweblog-username <USERNAME>`
    /// Any combination may be provided together. Omitted fields are preserved.
    Login {
        /// `OpenAPI` personal access token (`CNBLOGS_TOKEN` / Bearer PAT)
        #[clap(value_parser = NonEmptyStringValueParser::new())]
        token: Option<String>,
        /// `MetaWeblog` access token (distinct from the `OpenAPI` PAT)
        #[clap(long = "metaweblog-token", value_parser = NonEmptyStringValueParser::new())]
        metaweblog_token: Option<String>,
        /// `MetaWeblog` XML-RPC login name (often different from `blog_app`)
        #[clap(long = "metaweblog-username", value_parser = NonEmptyStringValueParser::new())]
        metaweblog_username: Option<String>,
    },
    /// Logout (clears `~/.cnblogs/token` only; environment variables are untouched)
    Logout,
    /// Show login status; when authenticated, refresh and show the profile
    Status,
    /// Print the effective `OpenAPI` token (environment overrides file)
    Token,
}

#[derive(serde::Serialize, Debug, Args)]
pub(crate) struct FollowArg {
    /// Page index (1-based)
    #[arg(long = "page-index", default_value_t = 1)]
    #[serde(rename = "pageIndex")]
    pub(crate) page_index: u64,

    /// Page size (default 20)
    #[arg(long = "page-size", default_value_t = 20)]
    #[serde(rename = "pageSize")]
    pub(crate) page_size: u64,
}
