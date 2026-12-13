use clap::{Args, Subcommand, ValueEnum, builder::NonEmptyStringValueParser};
use serde::Serialize;
use serde_json::{Value, json};

use crate::cli::validate_non_zero_id;
use crate::shared::error::{Error, Result};

#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
pub(crate) enum IngType {
    #[clap(name = "all", help = "All statuses")]
    All,
    /// Following users' statuses (`fo`)
    #[clap(name = "fo")]
    Following,
    /// Current user's statuses
    // #[clap(name = "my")]
    My,
    /// Recent commented statuses (`rc`)
    #[clap(name = "rc")]
    RecentComment,
    /// Comments published by the current user (`myc`)
    #[clap(name = "myc")]
    MyComment,
    /// Filter by tag (requires `--tag`)
    #[clap(name = "tag")]
    Tag,
}

impl IngType {
    pub(crate) const fn as_str(&self) -> &str {
        match self {
            Self::All => "all",
            Self::Following => "following",
            Self::My => "my",
            Self::RecentComment => "recentcomment",
            Self::MyComment => "mycomment",
            Self::Tag => "tag",
        }
    }
}

/// Create, list, show, reply to, or delete statuses (ings).
#[derive(Debug, Subcommand)]
pub(crate) enum IngAction {
    Create(IngContent),
    Delete(IngDelete),
    List(IngListArg),
    Replay(IngReplayContent),
    Show(IngShowDetail),
}

/// List statuses; combine with type and options to filter.
#[derive(Debug, Args, Serialize)]
pub(crate) struct IngListArg {
    /// List type (`all` / `fo` / `my` / `rc` / `myc` / `tag`)
    #[clap(value_enum, default_value_t = IngType::All)]
    #[serde(skip)]
    pub(crate) r#type: IngType,

    /// Page index (1-based)
    #[arg(long = "page-index", default_value_t = 1)]
    #[serde(rename = "pageIndex")]
    pub(crate) page_index: u64,

    /// Page size (default 20)
    #[arg(long = "page-size", default_value_t = 20)]
    #[serde(rename = "pageSize")]
    pub(crate) page_size: u64,

    /// Tag name; required when type is `tag`
    #[arg(
        long,
        required_if_eq("type", "tag"),
        value_parser = NonEmptyStringValueParser::new(),
    )]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tag: Option<String>,

    /// Omit comments; list statuses only
    #[arg(default_value = "false", long = "no")]
    #[serde(skip)]
    pub(crate) no_comment: bool,
}

/// Create a status.
///
/// Examples:
///
/// `cnblogs ing create "Hello World"`
///
/// `cnblogs ing create --tag lucky`
///
/// `cnblogs ing create "Hello World" --tag lucky --tag cnblogs`
#[derive(Debug, Args)]
pub(crate) struct IngContent {
    /// Status body; when empty, at least one `--tag` is required
    #[clap(value_parser = NonEmptyStringValueParser::new())]
    pub(crate) content: Option<String>,

    /// Create as a private status (default: public)
    #[arg(long = "is-private", short = 'p')]
    pub(crate) is_private: bool,

    /// Tag; repeatable (embedded as `[tag]` prefixes in the body)
    #[arg(short = 't', long = "tag", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) tag: Vec<String>,

    /// Print the `OpenAPI` request without sending it
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

impl IngContent {
    pub(crate) fn to_json(self) -> Value {
        let mut content = String::new();
        for x in &self.tag {
            if x.contains('[') && x.contains(']') {
                content.push_str(x);
            } else {
                content.push('[');
                content.push_str(x);
                content.push(']');
            }
        }

        if let Some(cc) = self.content {
            content.push_str(&cc);
        }

        json!({
            "content": content,
            "isPrivate": self.is_private,
            "clientType": 13,
        })
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.content.is_none() && self.tag.is_empty() {
            return Err(Error::Usage(
                "when content is empty, at least one --tag is required".into(),
            ));
        }
        Ok(())
    }
}

/// Delete a status, or a comment on a status when `--cid` is set.
#[derive(Debug, Args)]
pub(crate) struct IngDelete {
    /// Status id to delete
    #[arg(required = true, value_parser = validate_non_zero_id)]
    pub(crate) id: u64,

    /// Comment id; when set, deletes that comment instead of the status
    #[arg(long = "cid", value_parser = validate_non_zero_id)]
    pub(crate) comment_id: Option<u64>,

    /// Required confirmation for delete (not needed with `--dry-run`)
    #[arg(long = "yes")]
    pub(crate) yes: bool,

    /// Print the `OpenAPI` request without sending it
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

/// Reply to a status.
#[derive(Debug, Args)]
pub(crate) struct IngReplayContent {
    /// Comment body
    #[clap(value_parser = NonEmptyStringValueParser::new())]
    pub(crate) content: String,

    /// Status id to reply to
    #[arg(long, value_parser = validate_non_zero_id, required = true)]
    pub(crate) id: u64,

    /// Print the `OpenAPI` request without sending it
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}

/// Show one status by id.
#[derive(Debug, Args)]
pub(crate) struct IngShowDetail {
    /// Status id
    #[clap(value_parser = validate_non_zero_id)]
    pub(crate) id: u64,

    /// Include comments
    #[arg(long, short = 'c', default_value_t = false)]
    pub(crate) comments: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(body: Option<&str>, tags: &[&str], is_private: bool) -> IngContent {
        IngContent {
            content: body.map(str::to_owned),
            is_private,
            tag: tags.iter().map(|t| (*t).to_owned()).collect(),
            dry_run: false,
        }
    }

    #[test]
    fn to_json_sets_is_private_true() {
        let value = content(Some("hello"), &[], true).to_json();
        assert_eq!(value["content"], "hello");
        assert_eq!(value["isPrivate"], true);
        assert_eq!(value["clientType"], 13);
    }

    #[test]
    fn to_json_sets_is_private_false() {
        let value = content(Some("hello"), &["lucky"], false).to_json();
        assert_eq!(value["content"], "[lucky]hello");
        assert_eq!(value["isPrivate"], false);
        assert_eq!(value["clientType"], 13);
    }

    #[test]
    fn validate_requires_tag_when_content_empty() {
        let err = content(None, &[], false).validate().unwrap_err();
        assert!(matches!(err, Error::Usage(_)));
        assert_eq!(err.exit_code(), 2);
        assert!(content(None, &["t"], false).validate().is_ok());
        assert!(content(Some("hi"), &[], false).validate().is_ok());
    }
}
