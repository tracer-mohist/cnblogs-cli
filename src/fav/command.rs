use clap::{Args, Subcommand};
use serde::Serialize;

#[derive(Debug, Args)]
pub(crate) struct FaverateCommand {
    #[clap(subcommand)]
    pub(crate) commands: FaverateAction,
}

/// Browse favorites (`OpenAPI`).
#[derive(Debug, Subcommand)]
pub(crate) enum FaverateAction {
    /// List favorites (`OpenAPI`).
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
