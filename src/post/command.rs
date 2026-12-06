use std::path::PathBuf;

use clap::{Args, Subcommand, builder::NonEmptyStringValueParser};
use serde::Serialize;

use crate::cli::validate_non_zero_id;

#[derive(Debug, Args)]
pub(crate) struct PostCommand {
    #[clap(subcommand)]
    pub(crate) commands: PostAction,
}

#[derive(Debug, Subcommand)]
pub(crate) enum PostAction {
    /// Create a post from a local Markdown file (`MetaWeblog`; default draft).
    Create(CreateArgs),
    /// Update an existing post from a local Markdown file (`MetaWeblog`; keeps publish status unless flagged).
    Update(UpdateArgs),
    /// Delete a post (`MetaWeblog`; requires `--yes`).
    Delete(DeleteArgs),
    List(ListArgs),
    Replay(ReplayArgs),
    Show(ShowArgs),
}

/// Shared Markdown write options (CLI flags override front matter).
#[derive(Debug, Args)]
pub(crate) struct MarkdownWriteFlags {
    /// Post title (overrides front matter `title`)
    #[arg(long = "title", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) title: Option<String>,

    /// Category name; repeatable (overrides front matter `categories` when any given)
    #[arg(long = "category", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) category: Vec<String>,

    /// Tag name; repeatable (overrides front matter `tags` when any given)
    #[arg(long = "tag", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) tag: Vec<String>,

    /// Save as draft (`publish=false`). On create, this is the default when unspecified.
    #[arg(long = "draft", conflicts_with = "publish")]
    pub(crate) draft: bool,

    /// Publish (`publish=true`). On update without `--draft`/`--publish`/front-matter `draft`, existing status is kept.
    #[arg(long = "publish", conflicts_with = "draft")]
    pub(crate) publish: bool,

    /// Print the `MetaWeblog` request without sending it
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Args)]
pub(crate) struct CreateArgs {
    /// Local Markdown file (optional YAML-subset front matter)
    pub(crate) file: PathBuf,
    #[command(flatten)]
    pub(crate) flags: MarkdownWriteFlags,
}

#[derive(Debug, Args)]
pub(crate) struct UpdateArgs {
    /// Post id to update
    #[clap(value_parser = validate_non_zero_id)]
    pub(crate) id: u64,
    /// Local Markdown file (optional YAML-subset front matter)
    pub(crate) file: PathBuf,
    #[command(flatten)]
    pub(crate) flags: MarkdownWriteFlags,
}

#[derive(Debug, Args)]
pub(crate) struct DeleteArgs {
    /// Post id to delete
    #[clap(value_parser = validate_non_zero_id)]
    pub(crate) id: u64,
    /// Required confirmation for delete
    #[arg(long = "yes")]
    pub(crate) yes: bool,
    /// Print the `MetaWeblog` request without sending it
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

/// 随笔列表，可根据博客名称获取。
#[derive(Debug, Args, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListArgs {
    /// 博客名称，API 接口的 `blog_app`，默认当前用户，也可以指定。
    #[arg(
        value_name = "Blog name",
        help = "博客名称，api接口的blog_app，默认当前用户，也可以指定。",
        value_parser = NonEmptyStringValueParser::new()
    )]
    #[serde(skip)]
    pub(crate) name: Option<String>,

    /// 分页页码（从1开始）
    #[arg(long = "page-index", default_value_t = 1)]
    pub(crate) page_index: u64,

    /// 每页显示的条数，默认20
    #[arg(long = "page-size", default_value_t = 10)]
    pub(crate) page_size: u64,
}

/// 展示随笔内容
#[derive(Debug, Args, Serialize)]
pub(crate) struct ShowArgs {
    /// 随笔ID，必传
    #[serde(skip)]
    #[clap(value_parser = validate_non_zero_id, required = true)]
    pub(crate) id: u64,

    /// 展示评论，默认关闭评论，选择显示评论，则不展示随笔内容
    ///
    /// 目前API调用存在问题，未实现此功能，占位。
    #[serde(skip)]
    #[arg(long, short = 'c', default_value_t = false)]
    pub(crate) comments: bool,

    /// 分页页码（从1开始）
    #[arg(
        default_value_t = 1,
        long = "page-index",
        required_if_eq("comments", "true"),
        value_parser = validate_non_zero_id)]
    pub(crate) page_index: u64,

    /// 每页显示的条数，默认20
    #[arg(
        long = "page-size",
        default_value_t = 20,
        required_if_eq("comments", "true"),
        value_parser = validate_non_zero_id
    )]
    pub(crate) page_size: u64,
}

/// 博文评论回复
#[derive(Debug, Args, Serialize)]
pub(crate) struct ReplayArgs {
    /// 评论内容，必传
    #[serde(rename = "body")]
    #[clap(value_parser = NonEmptyStringValueParser::new(), required = true)]
    pub(crate) content: String,

    /// 随笔ID，必传
    #[serde(skip)]
    #[arg(long, value_parser = validate_non_zero_id, required = true)]
    pub(crate) id: u64,

    #[serde(skip)]
    #[arg(
        long,
        value_name = "Blog name",
        help = "博客名称，api接口的blog_app，默认当前用户，也可以指定。",
        value_parser = NonEmptyStringValueParser::new()
    )]
    /// 回复博客园名称，不传为当前登录账号的博客名称。
    pub(crate) name: Option<String>,
}
