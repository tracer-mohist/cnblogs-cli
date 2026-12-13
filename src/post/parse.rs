//! Parse `MetaWeblog` post structs (`getPost` / `getRecentPosts`).

use jiff::{Timestamp, civil::DateTime};

use crate::category::parse::is_pseudo_category;
use crate::post::write::{MARKDOWN_CATEGORY, parse_publish_from_get_post};
use crate::shared::error::{Error, Result};
use crate::shared::html_md::html_to_markdown;
use crate::shared::metaweblog::RpcValue;
use crate::shared::rfc3339_or_naive::parse_rfc3339_or_cnblogs_naive;
use crate::shared::timer::civil_to_cnblogs_timestamp;

use super::model::{MetaWeblogPostFull, MetaWeblogPostSummary};

/// Params for `metaWeblog.getRecentPosts(blogid, username, password, numberOfPosts)`.
pub(crate) fn get_recent_posts_params(
    username: &str,
    password: &str,
    number_of_posts: u64,
) -> Vec<RpcValue> {
    let n = i32::try_from(number_of_posts).unwrap_or(i32::MAX);
    vec![
        RpcValue::String(String::new()),
        RpcValue::String(username.to_owned()),
        RpcValue::String(password.to_owned()),
        RpcValue::Int(n),
    ]
}

/// Parse `metaWeblog.getRecentPosts` array into summaries.
pub(crate) fn parse_recent_posts(value: &RpcValue) -> Result<Vec<MetaWeblogPostSummary>> {
    let RpcValue::Array(items) = value else {
        return Err(Error::Decode(
            "metaWeblog.getRecentPosts expected array".into(),
        ));
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(parse_post_summary(item)?);
    }
    Ok(out)
}

/// Parse a single `metaWeblog.getPost` / recent-post struct into a summary.
pub(crate) fn parse_post_summary(value: &RpcValue) -> Result<MetaWeblogPostSummary> {
    let fields = PostFields::from_rpc(value)?;
    let id = fields
        .id
        .ok_or_else(|| Error::Decode("metaWeblog post missing postid / postId".into()))?;
    Ok(MetaWeblogPostSummary {
        id,
        title: fields.title.unwrap_or_default(),
        published: fields.published.unwrap_or(true),
        categories: fields.categories,
        tags: fields.tags,
        date_created: fields.date_created,
        url: fields.url,
    })
}

/// Parse `metaWeblog.getPost` into full metadata + Markdown body.
pub(crate) fn parse_post_full(value: &RpcValue) -> Result<MetaWeblogPostFull> {
    let fields = PostFields::from_rpc(value)?;
    let id = fields
        .id
        .ok_or_else(|| Error::Decode("metaWeblog.getPost missing postid / postId".into()))?;
    let description = fields.description.unwrap_or_default();
    let markdown = body_to_markdown(&description, &fields.categories_raw)?;
    Ok(MetaWeblogPostFull {
        id,
        title: fields.title.unwrap_or_default(),
        published: fields.published.unwrap_or(true),
        categories: fields.categories,
        tags: fields.tags,
        date_created: fields.date_created,
        url: fields.url,
        markdown,
    })
}

struct PostFields {
    id: Option<u64>,
    title: Option<String>,
    description: Option<String>,
    published: Option<bool>,
    categories: Vec<String>,
    /// Unfiltered categories (includes `[Markdown]`) for body format detection.
    categories_raw: Vec<String>,
    tags: Vec<String>,
    date_created: Option<Timestamp>,
    url: Option<String>,
}

impl PostFields {
    fn from_rpc(value: &RpcValue) -> Result<Self> {
        let RpcValue::Struct(members) = value else {
            return Err(Error::Decode("metaWeblog post expected struct".into()));
        };

        let mut id = None;
        let mut title = None;
        let mut description = None;
        let mut categories_raw = Vec::new();
        let mut tags = Vec::new();
        let mut date_created = None;
        let mut url = None;

        for (name, member) in members {
            match name.as_str() {
                "postid" | "postId" | "post_id" => {
                    id = parse_u64_value(member);
                }
                "title" => {
                    title = member.as_str().map(str::to_owned);
                }
                "description" => {
                    description = member.as_str().map(str::to_owned);
                }
                "categories" => {
                    categories_raw = parse_string_array(member);
                }
                "mt_keywords" | "mt_tags" | "mtKeywords" => {
                    if let Some(s) = member.as_str() {
                        tags = split_keywords(s);
                    }
                }
                "dateCreated" | "date_created" | "datecreated" => {
                    if let Some(s) = member.as_str() {
                        date_created = parse_metaweblog_datetime(s).ok();
                    }
                }
                "link" | "permalink" | "url" | "wp_slug" => {
                    if let Some(s) = member.as_str()
                        && !s.is_empty()
                    {
                        // Prefer explicit link/permalink over slug-only when both exist.
                        if url.is_none() || name == "link" || name == "permalink" || name == "url" {
                            url = Some(s.to_owned());
                        }
                    }
                }
                _ => {}
            }
        }

        let published = parse_publish_from_get_post(value);
        let categories = categories_raw
            .iter()
            .filter(|c| !is_pseudo_category(c))
            .cloned()
            .collect();

        Ok(Self {
            id,
            title,
            description,
            published,
            categories,
            categories_raw,
            tags,
            date_created,
            url,
        })
    }
}

fn parse_u64_value(value: &RpcValue) -> Option<u64> {
    if let Some(n) = value.as_int() {
        return u64::try_from(n).ok();
    }
    value.as_str()?.trim().parse::<u64>().ok()
}

fn parse_string_array(value: &RpcValue) -> Vec<String> {
    match value {
        RpcValue::Array(items) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect(),
        RpcValue::String(s) => split_keywords(s),
        _ => Vec::new(),
    }
}

fn split_keywords(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Convert post body to Markdown: keep native Markdown when `[Markdown]` is set.
fn body_to_markdown(description: &str, categories_raw: &[String]) -> Result<String> {
    let is_markdown = categories_raw
        .iter()
        .any(|c| c.eq_ignore_ascii_case(MARKDOWN_CATEGORY));
    if is_markdown {
        return Ok(description.to_owned());
    }
    html_to_markdown(description)
}

/// Parse `MetaWeblog` / `WordPress` `dateTime.iso8601` and Cnblogs civil forms into `+08:00`.
pub(crate) fn parse_metaweblog_datetime(raw: &str) -> Result<Timestamp> {
    let s = raw.trim();
    if s.is_empty() {
        return Err(Error::Decode("empty MetaWeblog datetime".into()));
    }
    if let Ok(ts) = parse_rfc3339_or_cnblogs_naive(s) {
        return Ok(ts);
    }
    // WordPress-style `YYYYMMDDTHH:MM:SS` (optional `Z` / offset suffix stripped for civil parse).
    if let Some(civil) = parse_compact_datetime(s) {
        return civil_to_cnblogs_timestamp(civil);
    }
    Err(Error::Decode(format!("invalid MetaWeblog datetime: {raw}")))
}

fn parse_compact_datetime(s: &str) -> Option<DateTime> {
    // Accept `20251206T12:00:00`, optional trailing `Z` / `+HH:MM` / `-HH:MM`.
    let mut core = s.trim();
    if let Some(idx) = core.find(['Z', 'z']) {
        core = core.get(..idx)?;
    } else if let Some(idx) = core.rfind('+') {
        core = core.get(..idx)?;
    } else if let Some(after_date) = core.get(9..) {
        // Offset after the `T` time portion only (not a dashed civil date).
        if let Some(rel) = after_date.find('-') {
            core = core.get(..9 + rel)?;
        }
    }
    if core.len() < 15 || core.as_bytes().get(8) != Some(&b'T') {
        return None;
    }
    let date_digits = core.as_bytes().get(..8)?;
    if !date_digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let year: i16 = core.get(0..4)?.parse().ok()?;
    let month: i8 = core.get(4..6)?.parse().ok()?;
    let day: i8 = core.get(6..8)?.parse().ok()?;
    let hour: i8 = core.get(9..11)?.parse().ok()?;
    let minute: i8 = core.get(12..14)?.parse().ok()?;
    let second: i8 = if core.len() >= 17 {
        core.get(15..17)?.parse().ok()?
    } else {
        0
    };
    DateTime::new(year, month, day, hour, minute, second, 0).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_post_struct(status: &str) -> RpcValue {
        RpcValue::Struct(vec![
            ("postid".into(), RpcValue::String("42".into())),
            ("title".into(), RpcValue::String("Hello".into())),
            (
                "description".into(),
                RpcValue::String("# Hello\n\nBody".into()),
            ),
            (
                "categories".into(),
                RpcValue::Array(vec![
                    RpcValue::String("[Markdown]".into()),
                    RpcValue::String("Rust".into()),
                ]),
            ),
            ("mt_keywords".into(), RpcValue::String("cli, agent".into())),
            (
                "dateCreated".into(),
                RpcValue::String("2026-01-02T03:04:05".into()),
            ),
            (
                "link".into(),
                RpcValue::String("https://www.cnblogs.com/ada/p/42".into()),
            ),
            ("post_status".into(), RpcValue::String(status.into())),
        ])
    }

    #[test]
    fn parse_summary_filters_markdown_marker_and_reads_tags() {
        let summary = parse_post_summary(&sample_post_struct("draft")).unwrap();
        assert_eq!(summary.id, 42);
        assert_eq!(summary.title, "Hello");
        assert!(!summary.published);
        assert_eq!(summary.categories, vec!["Rust".to_owned()]);
        assert_eq!(summary.tags, vec!["cli".to_owned(), "agent".to_owned()]);
        assert!(summary.date_created.is_some());
        assert_eq!(
            summary.url.as_deref(),
            Some("https://www.cnblogs.com/ada/p/42")
        );
    }

    #[test]
    fn parse_full_keeps_native_markdown_body() {
        let full = parse_post_full(&sample_post_struct("publish")).unwrap();
        assert!(full.published);
        assert_eq!(full.markdown, "# Hello\n\nBody");
    }

    #[test]
    fn parse_full_converts_html_without_markdown_marker() {
        let value = RpcValue::Struct(vec![
            ("postid".into(), RpcValue::Int(7)),
            ("title".into(), RpcValue::String("Html".into())),
            (
                "description".into(),
                RpcValue::String("<p>Hi <strong>there</strong></p>".into()),
            ),
            (
                "categories".into(),
                RpcValue::Array(vec![RpcValue::String("Notes".into())]),
            ),
            ("post_status".into(), RpcValue::String("publish".into())),
        ]);
        let full = parse_post_full(&value).unwrap();
        assert!(full.markdown.contains("Hi"), "{}", full.markdown);
        assert!(!full.markdown.contains("<p>"), "{}", full.markdown);
    }

    #[test]
    fn parse_recent_posts_array() {
        let value = RpcValue::Array(vec![sample_post_struct("draft")]);
        let posts = parse_recent_posts(&value).unwrap();
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0].id, 42);
    }

    #[test]
    fn parse_compact_wordpress_datetime() {
        let ts = parse_metaweblog_datetime("20260102T03:04:05").unwrap();
        let naive = parse_rfc3339_or_cnblogs_naive("2026-01-02T03:04:05").unwrap();
        assert_eq!(ts, naive);
    }

    #[test]
    fn get_recent_posts_params_shape() {
        let params = get_recent_posts_params("ada", "secret", 20);
        assert_eq!(params.len(), 4);
        assert_eq!(params[3], RpcValue::Int(20));
    }
}
