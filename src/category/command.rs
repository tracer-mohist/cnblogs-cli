use clap::{Args, Subcommand, builder::NonEmptyStringValueParser};

use crate::cli::validate_non_zero_id;

#[derive(Debug, Args)]
pub(crate) struct CategoryCommand {
    #[clap(subcommand)]
    pub(crate) commands: CategoryAction,
}

/// List, create, update, or delete blog categories.
#[derive(Debug, Subcommand)]
pub(crate) enum CategoryAction {
    /// List blog categories (`GET /v2/blog-category-types/1/categories`).
    List(ListArgs),
    /// Create a category (`POST /category/blog/1`).
    Create(CreateArgs),
    /// Update a category (`PUT /category/blog/{id}`).
    Update(UpdateArgs),
    /// Delete a category (`DELETE /category/blog/1/{id}`; `--yes`, and `--force` when non-empty).
    Delete(DeleteArgs),
}

#[derive(Debug, Args)]
pub(crate) struct ListArgs {
    /// List site preset categories (`GET /category/site`) instead of blog categories
    #[arg(long = "site")]
    pub(crate) site: bool,
}

#[derive(Debug, Args)]
pub(crate) struct CreateArgs {
    /// Category title
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub(crate) title: String,

    /// Category description (default empty)
    #[arg(long = "description", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) description: Option<String>,

    /// Create the category hidden (`visible: false`)
    #[arg(long = "hidden")]
    pub(crate) hidden: bool,

    /// Parent category id (`0` = top-level). Validated against the blog list before write.
    #[arg(long = "parent-id", value_parser = parse_parent_id_arg)]
    pub(crate) parent_id: Option<u64>,

    /// Print the request without sending it
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Args)]
pub(crate) struct UpdateArgs {
    /// Category id
    #[clap(value_parser = validate_non_zero_id)]
    pub(crate) id: u64,

    /// New title
    #[arg(long = "title", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) title: Option<String>,

    /// New description
    #[arg(long = "description")]
    pub(crate) description: Option<String>,

    /// Visibility (`true` or `false`)
    #[arg(long = "visible", value_parser = parse_bool_arg)]
    pub(crate) visible: Option<bool>,

    /// Sort order
    #[arg(long = "order", value_parser = parse_i64_arg)]
    pub(crate) order: Option<i64>,

    /// Parent category id (`0` clears to top-level). Validated against the blog list before write.
    #[arg(long = "parent-id", value_parser = parse_parent_id_arg)]
    pub(crate) parent_id: Option<u64>,

    /// Print supplied fields without sending; omitted fields keep current values
    /// (no network unless `--parent-id` needs validation)
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Args)]
pub(crate) struct DeleteArgs {
    /// Category id
    #[clap(value_parser = validate_non_zero_id)]
    pub(crate) id: u64,

    /// Required confirmation for delete
    #[arg(long = "yes")]
    pub(crate) yes: bool,

    /// Allow deleting a category that still has posts (`item_count` > 0)
    #[arg(long = "force")]
    pub(crate) force: bool,

    /// Print the delete plan with `item_count` and `post_ids` (read-only GETs; no DELETE)
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

fn parse_bool_arg(raw: &str) -> Result<bool, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err("expected true or false".to_owned()),
    }
}

fn parse_i64_arg(raw: &str) -> Result<i64, String> {
    raw.parse::<i64>()
        .map_err(|_err| format!("'{raw}' is not an integer"))
}

/// Parent ids may be `0` (top-level / clear).
fn parse_parent_id_arg(raw: &str) -> Result<u64, String> {
    raw.parse::<u64>()
        .map_err(|_err| format!("'{raw}' is not a valid parent id"))
}

impl UpdateArgs {
    pub(crate) const fn has_change(&self) -> bool {
        self.title.is_some()
            || self.description.is_some()
            || self.visible.is_some()
            || self.order.is_some()
            || self.parent_id.is_some()
    }
}
