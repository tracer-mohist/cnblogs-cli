use clap::{Args, Subcommand, builder::NonEmptyStringValueParser};

#[derive(Debug, Args)]
pub(crate) struct CategoryCommand {
    #[clap(subcommand)]
    pub(crate) commands: CategoryAction,
}

#[derive(Debug, Subcommand)]
pub(crate) enum CategoryAction {
    /// List categories (`metaWeblog.getCategories`; system markers like `[Markdown]` omitted).
    List(ListArgs),
    /// Create a category (`wp.newCategory`).
    Create(CreateArgs),
}

#[derive(Debug, Args)]
pub(crate) struct ListArgs;

#[derive(Debug, Args)]
pub(crate) struct CreateArgs {
    /// Category name as sent to `MetaWeblog` (`name` field)
    #[arg(value_parser = NonEmptyStringValueParser::new())]
    pub(crate) name: String,

    /// Print the `MetaWeblog` request without sending it
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}
