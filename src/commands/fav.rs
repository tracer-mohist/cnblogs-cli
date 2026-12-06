use clap::{Args, Subcommand};
use serde::Serialize;

#[derive(Debug, Args)]
pub(crate) struct FaverateCommand {
    #[clap(subcommand)]
    pub(crate) commands: FaverateAction,
}

#[derive(Debug, Subcommand)]
pub(crate) enum FaverateAction {
    List(ListArgs),
}

#[derive(Debug, Args, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListArgs {
    /// 分页页码（从1开始）
    #[arg(long = "page-index", default_value_t = 1)]
    pub(crate) page_index: u64,

    /// 每页显示的条数，默认20
    #[arg(long = "page-size", default_value_t = 10)]
    pub(crate) page_size: u64,
}
