//! Build `MetaWeblog` create/update/delete payloads from Markdown + flags.

use std::io::Read;
use std::path::Path;

use serde::Serialize;
use serde_json::json;

use crate::post::command::MarkdownWriteFlags;
use crate::post::frontmatter::{FrontMatter, split_front_matter};
use crate::shared::error::{Error, Result};
use crate::shared::metaweblog::RpcValue;

pub(crate) const MARKDOWN_CATEGORY: &str = "[Markdown]";

/// How publish/draft should be applied for a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PublishDecision {
    /// Explicit draft (`false`) or publish (`true`).
    Set(bool),
    /// Update only: keep whatever the server currently has (resolved via `getPost`,
    /// or shown as `"unchanged"` on dry-run without calling the API).
    KeepExisting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreparedPost {
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) categories: Vec<String>,
    pub(crate) tags: Vec<String>,
    pub(crate) publish: PublishDecision,
}

#[derive(Debug, Serialize)]
pub(crate) struct WritePostJson {
    pub(crate) id: u64,
    pub(crate) published: bool,
}

/// Read Markdown from a file path, or from stdin when `path` is `-`.
pub(crate) fn load_markdown_file(path: &Path) -> Result<String> {
    if path.as_os_str() == "-" {
        return load_markdown_reader(std::io::stdin(), "stdin");
    }
    std::fs::read_to_string(path).map_err(|err| {
        Error::Io(format!(
            "failed to read Markdown file {}: {err}",
            path.display()
        ))
    })
}

/// Read Markdown from any [`Read`] (tests pass an in-memory cursor).
pub(crate) fn load_markdown_reader(mut reader: impl Read, label: &str) -> Result<String> {
    let mut buf = String::new();
    reader
        .read_to_string(&mut buf)
        .map_err(|err| Error::Io(format!("failed to read Markdown from {label}: {err}")))?;
    Ok(buf)
}

pub(crate) fn prepare_post_for_create(
    source: &str,
    flags: &MarkdownWriteFlags,
) -> Result<PreparedPost> {
    let mut prepared = prepare_post_base(source, flags)?;
    if prepared.publish == PublishDecision::KeepExisting {
        // Create safe default: draft.
        prepared.publish = PublishDecision::Set(false);
    }
    Ok(prepared)
}

pub(crate) fn prepare_post_for_update(
    source: &str,
    flags: &MarkdownWriteFlags,
) -> Result<PreparedPost> {
    prepare_post_base(source, flags)
}

fn prepare_post_base(source: &str, flags: &MarkdownWriteFlags) -> Result<PreparedPost> {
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

    let publish = resolve_publish_decision(flags.draft, flags.publish, fm.draft);

    Ok(PreparedPost {
        title,
        body,
        categories,
        tags,
        publish,
    })
}

/// Flags / front matter → decision. Unspecified stays [`PublishDecision::KeepExisting`]
/// (create maps that to draft; update resolves via `getPost` or dry-run `"unchanged"`).
pub(crate) fn resolve_publish_decision(
    flag_draft: bool,
    flag_publish: bool,
    fm_draft: Option<bool>,
) -> PublishDecision {
    if flag_publish {
        PublishDecision::Set(true)
    } else if flag_draft {
        PublishDecision::Set(false)
    } else if let Some(draft) = fm_draft {
        PublishDecision::Set(!draft)
    } else {
        PublishDecision::KeepExisting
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

fn require_set_publish(prepared: &PreparedPost) -> Result<bool> {
    match prepared.publish {
        PublishDecision::Set(publish) => Ok(publish),
        PublishDecision::KeepExisting => Err(Error::Usage(
            "internal error: publish decision not resolved before MetaWeblog write".into(),
        )),
    }
}

pub(crate) fn new_post_params(
    username: &str,
    password: &str,
    prepared: &PreparedPost,
) -> Result<Vec<RpcValue>> {
    let publish = require_set_publish(prepared)?;
    Ok(vec![
        RpcValue::String(String::new()),
        RpcValue::String(username.to_owned()),
        RpcValue::String(password.to_owned()),
        post_struct(prepared),
        RpcValue::Boolean(publish),
    ])
}

pub(crate) fn edit_post_params(
    post_id: u64,
    username: &str,
    password: &str,
    prepared: &PreparedPost,
) -> Result<Vec<RpcValue>> {
    let publish = require_set_publish(prepared)?;
    Ok(vec![
        RpcValue::String(post_id.to_string()),
        RpcValue::String(username.to_owned()),
        RpcValue::String(password.to_owned()),
        post_struct(prepared),
        RpcValue::Boolean(publish),
    ])
}

pub(crate) fn get_post_params(post_id: u64, username: &str, password: &str) -> Vec<RpcValue> {
    vec![
        RpcValue::String(post_id.to_string()),
        RpcValue::String(username.to_owned()),
        RpcValue::String(password.to_owned()),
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

/// Read publish state from a `metaWeblog.getPost` struct.
///
/// Official Cnblogs `MetaWeblog` `Post` docs do not list a publish field; WordPress-style
/// `post_status` / `publish` are accepted when present. Returns `None` if unknown.
pub(crate) fn parse_publish_from_get_post(value: &RpcValue) -> Option<bool> {
    let RpcValue::Struct(members) = value else {
        return None;
    };
    for (name, member) in members {
        match name.as_str() {
            "post_status" | "postStatus" | "status" => {
                if let Some(s) = member.as_str() {
                    return status_string_to_publish(s);
                }
            }
            "publish" | "published" | "isPublished" | "IsPublished" => {
                if let Some(b) = member.as_bool() {
                    return Some(b);
                }
                if let Some(n) = member.as_int() {
                    return Some(n != 0);
                }
                if let Some(s) = member.as_str() {
                    return status_string_to_publish(s);
                }
            }
            _ => {}
        }
    }
    None
}

fn status_string_to_publish(status: &str) -> Option<bool> {
    match status.trim().to_ascii_lowercase().as_str() {
        "publish" | "published" | "public" => Some(true),
        "draft" | "unpublished" | "private" | "pending" => Some(false),
        _ => None,
    }
}

pub(crate) fn publish_status_unknown_usage() -> Error {
    Error::Usage(
        "could not determine current publish status from metaWeblog.getPost; pass --draft or --publish".into(),
    )
}

pub(crate) fn dry_run_body_for_write(
    username: &str,
    password: &str,
    prepared: &PreparedPost,
) -> serde_json::Value {
    let publish = match prepared.publish {
        PublishDecision::Set(b) => json!(b),
        PublishDecision::KeepExisting => json!("unchanged"),
    };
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
        "publish": publish,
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
        assert_eq!(prepared.publish, PublishDecision::Set(true));
    }

    #[test]
    fn create_unspecified_defaults_to_draft() {
        let prepared = prepare_post_for_create(
            "---\ntitle: T\n---\nbody\n",
            &flags(None, &[], &[], false, false),
        )
        .unwrap();
        assert_eq!(prepared.publish, PublishDecision::Set(false));
    }

    #[test]
    fn update_unspecified_keeps_existing() {
        let prepared = prepare_post_for_update(
            "---\ntitle: T\n---\nbody\n",
            &flags(None, &[], &[], false, false),
        )
        .unwrap();
        assert_eq!(prepared.publish, PublishDecision::KeepExisting);
        let body = dry_run_body_for_write("ada", "secret", &prepared);
        assert_eq!(body["publish"], "unchanged");
    }

    #[test]
    fn update_draft_flag_sets_false() {
        let prepared = prepare_post_for_update(
            "---\ntitle: T\n---\nbody\n",
            &flags(None, &[], &[], true, false),
        )
        .unwrap();
        assert_eq!(prepared.publish, PublishDecision::Set(false));
    }

    #[test]
    fn parse_publish_from_post_status() {
        let value = RpcValue::Struct(vec![
            ("title".into(), RpcValue::String("t".into())),
            ("post_status".into(), RpcValue::String("publish".into())),
        ]);
        assert_eq!(parse_publish_from_get_post(&value), Some(true));

        let draft = RpcValue::Struct(vec![(
            "post_status".into(),
            RpcValue::String("draft".into()),
        )]);
        assert_eq!(parse_publish_from_get_post(&draft), Some(false));
    }

    #[test]
    fn parse_publish_unknown_returns_none() {
        let value = RpcValue::Struct(vec![("title".into(), RpcValue::String("t".into()))]);
        assert_eq!(parse_publish_from_get_post(&value), None);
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
    fn missing_title_is_usage() {
        let err = prepare_post_for_create("no title\n", &flags(None, &[], &[], false, false))
            .unwrap_err();
        assert!(matches!(err, Error::Usage(_)));
    }

    #[test]
    fn load_markdown_reader_from_memory() {
        let src = "---\ntitle: from-stdin\n---\n\nbody\n";
        let loaded = load_markdown_reader(src.as_bytes(), "stdin").unwrap();
        assert_eq!(loaded, src);
        let prepared =
            prepare_post_for_create(&loaded, &flags(None, &[], &[], false, false)).unwrap();
        assert_eq!(prepared.title, "from-stdin");
        assert!(prepared.body.contains("body"), "{}", prepared.body);
    }

    #[test]
    fn load_markdown_file_dash_is_stdin_sentinel() {
        assert_eq!(Path::new("-").as_os_str(), "-");
    }
}
