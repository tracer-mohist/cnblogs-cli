//!
//! 认证子命令
//!

use clap::{Args, Subcommand, builder::NonEmptyStringValueParser};

#[derive(Debug, Args)]
pub(crate) struct UserCommand {
    #[clap(subcommand)]
    pub(crate) commands: UserAction,
}

/// 提供通过 access token 登录，状态查询，退出，显示当前 token 功能
#[derive(Debug, Subcommand)]
pub(crate) enum UserAction {
    /// 查看用户粉丝列表
    Follower(FollowArg),
    /// 查看用户关注列表
    Following(FollowArg),
    /// 登录：写入 `OpenAPI` PAT 和/或 `MetaWeblog` token。
    ///
    /// `OpenAPI`：`cnblogs user login <PAT>`
    /// `MetaWeblog`：`cnblogs user login --metaweblog-token <TOKEN>`
    /// 可同时提供两者。
    Login {
        /// `OpenAPI` personal access token（`CNBLOGS_TOKEN` / Bearer PAT）
        #[clap(value_parser = NonEmptyStringValueParser::new())]
        token: Option<String>,
        /// `MetaWeblog` access token（与 `OpenAPI` PAT 不同）
        #[clap(long = "metaweblog-token", value_parser = NonEmptyStringValueParser::new())]
        metaweblog_token: Option<String>,
    },
    /// 用户退出（仅清除 `~/.cnblogs/token`；环境变量不受影响）
    Logout,
    /// 查看登录状态；已登录时刷新并显示用户信息
    Status,
    /// 显示当前生效的 `OpenAPI` token（环境变量优先于文件）
    Token,
}

#[derive(serde::Serialize, Debug, Args)]
pub(crate) struct FollowArg {
    /// 分页页码（从1开始）
    #[arg(long = "page-index", default_value_t = 1)]
    #[serde(rename = "pageIndex")]
    pub(crate) page_index: u64,

    /// 每页显示的条数，默认20
    #[arg(long = "page-size", default_value_t = 20)]
    #[serde(rename = "pageSize")]
    pub(crate) page_size: u64,
}
