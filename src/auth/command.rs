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
    /// Login: write an `OpenAPI` PAT and/or `MetaWeblog` token.
    ///
    /// `OpenAPI`: `cnblogs user login <PAT>`
    /// `MetaWeblog`: `cnblogs user login --metaweblog-token <TOKEN>`
    /// Both may be provided together.
    Login {
        /// `OpenAPI` personal access token (`CNBLOGS_TOKEN` / Bearer PAT)
        #[clap(value_parser = NonEmptyStringValueParser::new())]
        token: Option<String>,
        /// `MetaWeblog` access token (distinct from the `OpenAPI` PAT)
        #[clap(long = "metaweblog-token", value_parser = NonEmptyStringValueParser::new())]
        metaweblog_token: Option<String>,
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
