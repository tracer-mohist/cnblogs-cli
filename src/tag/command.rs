use clap::{Args, Subcommand};

#[derive(Debug, Args)]
pub(crate) struct TagCommand {
    #[clap(subcommand)]
    pub(crate) commands: TagAction,
}

#[derive(Debug, Subcommand)]
pub(crate) enum TagAction {
    /// List tags (`GET /tags/list`).
    List,
}
