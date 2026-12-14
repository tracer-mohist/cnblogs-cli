use clap::{Args, Subcommand};
use serde::Serialize;

#[derive(Debug, Args)]
pub(crate) struct NewsCommand {
    #[clap(subcommand)]
    pub(crate) commands: NewsAction,
}

/// Browse Cnblogs news items.
#[derive(Debug, Subcommand)]
pub(crate) enum NewsAction {
    /// List news items (`OpenAPI`).
    List(ListArgs),
}

#[derive(Debug, Args, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListArgs {
    /// Page index (1-based)
    #[arg(long = "page-index", default_value_t = 1)]
    pub(crate) page_index: u64,

    /// Page size (default 10)
    #[arg(long = "page-size", default_value_t = 10)]
    pub(crate) page_size: u64,
}
