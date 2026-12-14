use clap::{Args, Subcommand};

#[derive(Debug, Args)]
pub(crate) struct TagCommand {
    #[clap(subcommand)]
    pub(crate) commands: TagAction,
}

/// List blog tags (read-only; rename/merge via `post update --tag`).
#[derive(Debug, Subcommand)]
pub(crate) enum TagAction {
    /// List tags (`GET /tags/list`). Tags are changed only through posts.
    List,
}
