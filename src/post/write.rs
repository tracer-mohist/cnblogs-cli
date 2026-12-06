//! Build `MetaWeblog` create/update/delete payloads from Markdown + flags.

use std::path::Path;

use serde::Serialize;
use serde_json::json;

use crate::post::command::MarkdownWriteFlags;
use crate::post::frontmatter::{FrontMatter, split_front_matter};
use crate::shared::error::{Error, Result};
use crate::shared::metaweblog::RpcValue;

pub(crate) const MARKDOWN_CATEGORY: &str = "[Markdown]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreparedPost {
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) categories: Vec<String>,
    pub(crate) tags: Vec<String>,
    /// `true` = publish; `false` = draft (safe default).
    pub(crate) publish: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct WritePostJson {
    pub(crate) id: u64,
    pub(crate) published: bool,
}

pub(crate) fn load_markdown_file(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|err| {
        Error::Io(format!(
            "failed to read Markdown file {}: {err}",
            path.display()
        ))
    })
}

pub(crate) fn prepare_post(source: &str, flags: &MarkdownWriteFlags) -> Result<PreparedPost> {
    let (fm, body) = split_front_matter(source)?;
    merge_post(fm, body, flags)
}

pub(crate) fn merge_post(
    fm: FrontMatter,
    body: String,
    flags: &MarkdownWriteFlags,
) -> Result<PreparedPost> {
    let title = flags
        .title
        .clone()
        .or(fm.title)
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| {
            Error::Usage("post title is required (pass --title or set front matter title)".into())
        })?;

    let categories = if flags.category.is_empty() {
        fm.categories
    } else {
        flags.category.clone()
    };
    let tags = if flags.tag.is_empty() {
        fm.tags
    } else {
        flags.tag.clone()
    };

    let publish = resolve_publish(flags.draft, flags.publish, fm.draft);

    Ok(PreparedPost {
        title,
        body,
        categories,
        tags,
        publish,
    })
}

/// Default is draft (`publish=false`) unless `--publish` or front matter `draft: false`.
pub(crate) fn resolve_publish(
    flag_draft: bool,
    flag_publish: bool,
    fm_draft: Option<bool>,
) -> bool {
    if flag_publish {
        true
    } else if flag_draft {
        false
    } else if let Some(draft) = fm_draft {
        !draft
    } else {
        false
    }
}

pub(crate) fn with_markdown_category(categories: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(categories.len() + 1);
    if !categories.iter().any(|c| c == MARKDOWN_CATEGORY) {
        out.push(MARKDOWN_CATEGORY.to_owned());
    }
    out.extend(categories.iter().cloned());
    out
}

pub(crate) fn post_struct(prepared: &PreparedPost) -> RpcValue {
    let categories = with_markdown_category(&prepared.categories);
    let mut members = vec![
        ("title".into(), RpcValue::String(prepared.title.clone())),
        (
            "description".into(),
            RpcValue::String(prepared.body.clone()),
        ),
        ("dateCreated".into(), RpcValue::Int(0)),
        (
            "categories".into(),
            RpcValue::Array(categories.into_iter().map(RpcValue::String).collect()),
        ),
    ];
    if !prepared.tags.is_empty() {
        members.push((
            "mt_keywords".into(),
            RpcValue::String(prepared.tags.join(",")),
        ));
    }
    RpcValue::Struct(members)
}

pub(crate) fn new_post_params(
    username: &str,
    password: &str,
    prepared: &PreparedPost,
) -> Vec<RpcValue> {
    vec![
        RpcValue::String(String::new()),
        RpcValue::String(username.to_owned()),
        RpcValue::String(password.to_owned()),
        post_struct(prepared),
        RpcValue::Boolean(prepared.publish),
    ]
}

pub(crate) fn edit_post_params(
    post_id: u64,
    username: &str,
    password: &str,
    prepared: &PreparedPost,
) -> Vec<RpcValue> {
    vec![
        RpcValue::String(post_id.to_string()),
        RpcValue::String(username.to_owned()),
        RpcValue::String(password.to_owned()),
        post_struct(prepared),
        RpcValue::Boolean(prepared.publish),
    ]
}

pub(crate) fn delete_post_params(post_id: u64, username: &str, password: &str) -> Vec<RpcValue> {
    vec![
        RpcValue::String(String::new()),
        RpcValue::String(post_id.to_string()),
        RpcValue::String(username.to_owned()),
        RpcValue::String(password.to_owned()),
        RpcValue::Boolean(true),
    ]
}

pub(crate) fn dry_run_body_for_write(
    username: &str,
    password: &str,
    prepared: &PreparedPost,
) -> serde_json::Value {
    json!({
        "blogid": "",
        "username": username,
        "password": password,
        "post": {
            "title": prepared.title,
            "description": prepared.body,
            "categories": with_markdown_category(&prepared.categories),
            "mt_keywords": prepared.tags.join(","),
        },
        "publish": prepared.publish,
    })
}

pub(crate) fn dry_run_body_for_delete(
    post_id: u64,
    username: &str,
    password: &str,
) -> serde_json::Value {
    json!({
        "appKey": "",
        "postid": post_id.to_string(),
        "username": username,
        "password": password,
        "publish": true,
    })
}

pub(crate) fn parse_new_post_id(value: &RpcValue) -> Result<u64> {
    let s = value
        .as_str()
        .ok_or_else(|| Error::Decode("metaWeblog.newPost expected string post id".into()))?;
    s.parse::<u64>()
        .map_err(|err| Error::Decode(format!("metaWeblog.newPost id '{s}': {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::post::frontmatter::FrontMatter;

    fn flags(
        title: Option<&str>,
        category: &[&str],
        tag: &[&str],
        draft: bool,
        publish: bool,
    ) -> MarkdownWriteFlags {
        MarkdownWriteFlags {
            title: title.map(str::to_owned),
            category: category.iter().map(|s| (*s).to_owned()).collect(),
            tag: tag.iter().map(|s| (*s).to_owned()).collect(),
            draft,
            publish,
            dry_run: false,
        }
    }

    #[test]
    fn flag_title_overrides_front_matter() {
        let fm = FrontMatter {
            title: Some("fm".into()),
            categories: vec!["c1".into()],
            tags: vec!["t1".into()],
            draft: Some(true),
        };
        let prepared = merge_post(
            fm,
            "body".into(),
            &flags(Some("cli"), &["c2"], &["t2"], false, true),
        )
        .unwrap();
        assert_eq!(prepared.title, "cli");
        assert_eq!(prepared.categories, vec!["c2"]);
        assert_eq!(prepared.tags, vec!["t2"]);
        assert!(prepared.publish);
    }

    #[test]
    fn default_is_draft() {
        assert!(!resolve_publish(false, false, None));
        assert!(!resolve_publish(false, false, Some(true)));
        assert!(resolve_publish(false, false, Some(false)));
        assert!(resolve_publish(false, true, Some(true)));
        assert!(!resolve_publish(true, false, Some(false)));
    }

    #[test]
    fn markdown_category_injected_once() {
        assert_eq!(
            with_markdown_category(&["rust".into()]),
            vec![MARKDOWN_CATEGORY, "rust"]
        );
        assert_eq!(
            with_markdown_category(&[MARKDOWN_CATEGORY.into(), "rust".into()]),
            vec![MARKDOWN_CATEGORY, "rust"]
        );
    }

    #[test]
    fn prepare_post_from_markdown() {
        let src = "---\ntitle: T\ncategories: [c]\ntags: [x]\n---\nhello\n";
        let prepared = prepare_post(src, &flags(None, &[], &[], false, false)).unwrap();
        assert_eq!(prepared.title, "T");
        assert!(!prepared.publish);
        assert_eq!(prepared.body, "hello\n");
    }

    #[test]
    fn missing_title_is_usage() {
        let err = prepare_post("no title\n", &flags(None, &[], &[], false, false)).unwrap_err();
        assert!(matches!(err, Error::Usage(_)));
    }
}
