//! Auth / user subcommands.

use clap::{Args, Subcommand};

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
    /// Login: write an `OpenAPI` personal access token (`CNBLOGS_TOKEN`).
    ///
    /// Provide the secret via `CNBLOGS_TOKEN` or stdin — never on argv.
    Login {
        /// Print the credential write without calling the network or writing the file
        #[arg(long = "dry-run")]
        dry_run: bool,
    },
    /// Logout (clears `~/.cnblogs/token` only; environment variables are untouched)
    Logout {
        /// Print the credential clear without writing the file
        #[arg(long = "dry-run")]
        dry_run: bool,
    },
    /// Show login status; when authenticated, refresh and show the profile
    Status,
    /// Print the effective `OpenAPI` token (requires `--reveal`; prefer `user status`)
    Token {
        /// Explicitly print the secret to stdout (dangerous in shared shells/logs)
        #[arg(long = "reveal")]
        reveal: bool,
    },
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
