use std::path::PathBuf;

use clap::{Args, Subcommand, builder::NonEmptyStringValueParser};
use serde::Serialize;

use crate::cli::{validate_non_zero_id, validate_post_id};

#[derive(Debug, Args)]
pub(crate) struct PostCommand {
    #[clap(subcommand)]
    pub(crate) commands: PostAction,
}

/// Create, update, list, show, comment on, or delete blog posts.
#[derive(Debug, Subcommand)]
pub(crate) enum PostAction {
    /// Create a post from a local Markdown file (default draft).
    Create(CreateArgs),
    /// Update an existing post (keeps omitted fields and publish status unless flagged).
    Update(UpdateArgs),
    /// Delete a post (requires `--yes` unless `--dry-run`).
    Delete(DeleteArgs),
    List(ListArgs),
    /// List or create post comments (`OpenAPI`).
    Comment(CommentCommand),
    /// Deprecated alias for `post comment create` (hidden; removed in the next minor).
    #[command(hide = true)]
    Replay(ReplayArgs),
    Show(ShowArgs),
}

#[derive(Debug, Args)]
pub(crate) struct CommentCommand {
    #[clap(subcommand)]
    pub(crate) action: CommentAction,
}

#[derive(Debug, Subcommand)]
pub(crate) enum CommentAction {
    /// List comments for a post (`GET /api/blogs/{blogApp}/posts/{postId}/comments`).
    List(CommentListArgs),
    /// Create a comment on a post (`POST …/comments`).
    Create(CommentCreateArgs),
}

#[derive(Debug, Args, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CommentListArgs {
    /// Post id (`1..=2147483647`)
    #[serde(skip)]
    #[clap(value_parser = validate_post_id)]
    pub(crate) id: u64,

    /// Blog app / blog name (`blog_app`); default from cache or `CNBLOGS_BLOG_APP`
    #[serde(skip)]
    #[arg(long = "name", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) name: Option<String>,

    /// Page index (1-based)
    #[arg(long = "page-index", default_value_t = 1)]
    pub(crate) page_index: u64,

    /// Page size (default 20)
    #[arg(long = "page-size", default_value_t = 20)]
    pub(crate) page_size: u64,
}

#[derive(Debug, Args)]
pub(crate) struct CommentCreateArgs {
    /// Post id (`1..=2147483647`)
    #[clap(value_parser = validate_post_id)]
    pub(crate) id: u64,

    /// Comment body
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub(crate) body: String,

    /// Blog app / blog name (`blog_app`); default from cache or `CNBLOGS_BLOG_APP`
    #[arg(long = "name", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) name: Option<String>,

    /// Print the `OpenAPI` request without sending it
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

/// Shared Markdown write options (CLI flags override front matter).
#[derive(Debug, Args)]
pub(crate) struct MarkdownWriteFlags {
    /// Post title (overrides front matter `title`)
    #[arg(long = "title", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) title: Option<String>,

    /// Category name; repeatable (overrides front matter `categories` when any category flag is given)
    #[arg(long = "category", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) category: Vec<String>,

    /// Category id; repeatable (overrides front matter `categories` when any category flag is given)
    #[arg(long = "category-id", value_parser = validate_non_zero_id)]
    pub(crate) category_id: Vec<u64>,

    /// Tag name; repeatable. Any `--tag` replaces the full tag set (overrides front matter `tags`). Omit to leave tags unchanged on update.
    #[arg(long = "tag", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) tag: Vec<String>,

    /// Post summary (`description` on the write API / public list). Overrides front matter `description`.
    /// On update, omit to leave the current summary unchanged; pass an empty value to clear it.
    #[arg(long = "description", num_args = 1, allow_hyphen_values = true)]
    pub(crate) description: Option<String>,

    /// Save as draft (`publish=false`). On create, this is the default when unspecified.
    #[arg(long = "draft", conflicts_with = "publish")]
    pub(crate) draft: bool,

    /// Publish (`publish=true`). On update without `--draft`/`--publish`/front-matter `draft`, existing status is kept.
    #[arg(long = "publish", conflicts_with = "draft")]
    pub(crate) publish: bool,

    /// Submit a published post to the homepage candidate area (`inSiteCandidate` on `POST /posts`)
    #[arg(long = "in-site-candidate")]
    pub(crate) in_site_candidate: bool,

    /// Site category id for homepage candidate submission (`siteCategoryId`). List ids with `category list --site`.
    #[arg(long = "site-category-id", value_parser = validate_non_zero_id)]
    pub(crate) site_category_id: Option<u64>,

    /// Print the write-API request without sending it (update: omitted fields listed as unchanged; no network)
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Args)]
pub(crate) struct CreateArgs {
    /// Local Markdown file, or `-` to read from stdin (optional YAML-subset front matter)
    pub(crate) file: PathBuf,
    #[command(flatten)]
    pub(crate) flags: MarkdownWriteFlags,
}

#[derive(Debug, Args)]
pub(crate) struct UpdateArgs {
    /// Post id to update (`1..=2147483647`)
    #[clap(value_parser = validate_post_id)]
    pub(crate) id: u64,
    /// Local Markdown file, or `-` to read from stdin (optional YAML-subset front matter).
    /// Omit to change only metadata or publish flags.
    pub(crate) file: Option<PathBuf>,
    #[command(flatten)]
    pub(crate) flags: MarkdownWriteFlags,
}

#[derive(Debug, Args)]
pub(crate) struct DeleteArgs {
    /// Post id to delete (`1..=2147483647`)
    #[clap(value_parser = validate_post_id)]
    pub(crate) id: u64,
    /// Required confirmation for delete
    #[arg(long = "yes")]
    pub(crate) yes: bool,
    /// Print the delete request without sending it (`--dry-run` is checked before `--yes`)
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

/// List posts. A blog name lists that blog's public posts on `OpenAPI`.
/// No name, or `--include-drafts` / `--category-id` / `--search` /
/// `--with-taxonomies`, uses the write API.
#[derive(Debug, Args, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListArgs {
    /// Blog app / blog name (`blog_app`); default current user
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    #[serde(skip)]
    pub(crate) name: Option<String>,

    /// Page index (1-based)
    #[arg(long = "page-index", default_value_t = 1)]
    pub(crate) page_index: u64,

    /// Page size (default 10)
    #[arg(long = "page-size", default_value_t = 10)]
    pub(crate) page_size: u64,

    /// Include drafts via the write API (`GET /posts/list`)
    #[arg(long = "include-drafts")]
    #[serde(skip)]
    pub(crate) include_drafts: bool,

    /// Filter the authenticated write-API list by category id
    #[arg(long = "category-id", value_parser = validate_non_zero_id)]
    #[serde(skip)]
    pub(crate) category_id: Option<u64>,

    /// Search the authenticated write-API list
    #[arg(long = "search", value_parser = NonEmptyStringValueParser::new())]
    #[serde(skip)]
    pub(crate) search: Option<String>,

    /// Attach each post's `category_ids` and `tags` (write API). Uses list
    /// fields when present; otherwise one `GET /posts/{id}` per item on the page.
    #[arg(long = "with-taxonomies")]
    #[serde(skip)]
    pub(crate) with_taxonomies: bool,
}

/// Show a post body (`OpenAPI`), full write-API metadata, or comments.
#[derive(Debug, Args, Serialize)]
pub(crate) struct ShowArgs {
    /// Post id (`1..=2147483647`)
    #[serde(skip)]
    #[clap(value_parser = validate_post_id, required = true)]
    pub(crate) id: u64,

    /// Blog app / blog name (`blog_app`); used for `--comments` and `--full`
    #[serde(skip)]
    #[arg(long = "name", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) name: Option<String>,

    /// Show comments instead of the post body (`OpenAPI` comment list)
    #[serde(skip)]
    #[arg(long, short = 'c', default_value_t = false, conflicts_with = "full")]
    pub(crate) comments: bool,

    /// Full metadata + raw Markdown via `GET /posts/{id}` on the write API (includes drafts)
    #[serde(skip)]
    #[arg(long = "full", conflicts_with = "comments")]
    pub(crate) full: bool,

    /// Page index for `--comments` (1-based)
    #[arg(
        default_value_t = 1,
        long = "page-index",
        value_parser = validate_non_zero_id
    )]
    pub(crate) page_index: u64,

    /// Page size for `--comments` (default 20)
    #[arg(
        long = "page-size",
        default_value_t = 20,
        value_parser = validate_non_zero_id
    )]
    pub(crate) page_size: u64,
}

/// Deprecated `post replay` args (alias of `post comment create`).
#[derive(Debug, Args)]
pub(crate) struct ReplayArgs {
    /// Comment body
    #[clap(value_parser = NonEmptyStringValueParser::new(), required = true)]
    pub(crate) content: String,

    /// Post id (`1..=2147483647`)
    #[arg(long, value_parser = validate_post_id, required = true)]
    pub(crate) id: u64,

    /// Blog app / blog name
    #[arg(
        long,
        value_name = "Blog name",
        value_parser = NonEmptyStringValueParser::new()
    )]
    pub(crate) name: Option<String>,
}
