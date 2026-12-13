use jiff::Timestamp;
use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};

use crate::shared::error::Result;
use crate::shared::html_md::html_to_markdown;

#[derive(Debug, Deserialize, Serialize, Default)]
#[serde(default)]
#[serde(rename_all(deserialize = "PascalCase", serialize = "snake_case"))]
pub(crate) struct PostInfo {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) url: String,
    pub(crate) description: String,
    pub(crate) author: String,
    pub(crate) blog_app: String,
    pub(crate) avatar: String,
    #[serde(with = "crate::shared::rfc3339_or_naive")]
    pub(crate) post_date: Timestamp,
    pub(crate) view_count: u32,
    pub(crate) comment_count: u32,
    pub(crate) digg_count: u32,
}

impl PostInfo {
    pub(crate) fn into_format(self) -> String {
        let view_count = if self.view_count != 0 {
            format!("[阅读数：{}]", self.view_count)
        } else {
            String::new()
        };

        let comment_count = if self.comment_count != 0 {
            format!("[评论数：{}]", self.comment_count)
        } else {
            String::new()
        };

        let digg_count = if self.digg_count != 0 {
            format!("[点赞数：{}]", self.digg_count)
        } else {
            String::new()
        };
        format!(
            "[#{id}] {title}{space:>4}[{author}]{view_count}{comment_count}{digg_count}",
            id = self.id.bright_green(),
            title = self.title.bold().bright_magenta(),
            author = self.author,
            space = "",
        )
    }

    pub(crate) fn as_markdown_header(&self) -> String {
        format!("# {title}\n", title = self.title)
    }

    pub(crate) fn as_markdown_foot(&self) -> String {
        format!(
            "\n[阅读数：{vc}]  [评论数：{cc}]  [点赞数：{dc}]  [创建时间：{time}]",
            vc = self.view_count,
            cc = self.comment_count,
            dc = self.digg_count,
            time = self.post_date,
        )
    }
}

/// JSON shape for `post show --json` (`OpenAPI` body path).
#[derive(Debug, Serialize)]
pub(crate) struct PostShowJson {
    pub(crate) id: u64,
    pub(crate) markdown: String,
}

/// JSON / display row for `post list --include-drafts` (`metaWeblog.getRecentPosts`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct MetaWeblogPostSummary {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) published: bool,
    pub(crate) categories: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(serialize_with = "serialize_opt_timestamp")]
    pub(crate) date_created: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) url: Option<String>,
}

impl MetaWeblogPostSummary {
    pub(crate) fn into_format(self) -> String {
        let state = if self.published { "published" } else { "draft" };
        let when = self
            .date_created
            .map_or_else(String::new, |ts| format!(" ({ts})"));
        format!(
            "[#{id}] [{state}] {title}{when}",
            id = self.id.bright_green(),
            state = state.bright_cyan(),
            title = self.title.bold().bright_magenta(),
        )
    }
}

/// JSON shape for `post show --full --json` (`metaWeblog.getPost`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct MetaWeblogPostFull {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) published: bool,
    pub(crate) categories: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(serialize_with = "serialize_opt_timestamp")]
    pub(crate) date_created: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) url: Option<String>,
    pub(crate) markdown: String,
}

impl MetaWeblogPostFull {
    pub(crate) fn into_human(self) -> String {
        let state = if self.published { "published" } else { "draft" };
        let mut head = format!(
            "id: {id}\ntitle: {title}\nstatus: {state}\n",
            id = self.id,
            title = self.title,
        );
        if !self.categories.is_empty() {
            head.push_str("categories: ");
            head.push_str(&self.categories.join(", "));
            head.push('\n');
        }
        if !self.tags.is_empty() {
            head.push_str("tags: ");
            head.push_str(&self.tags.join(", "));
            head.push('\n');
        }
        if let Some(ts) = self.date_created {
            head.push_str("date_created: ");
            head.push_str(&ts.to_string());
            head.push('\n');
        }
        if let Some(url) = &self.url {
            head.push_str("url: ");
            head.push_str(url);
            head.push('\n');
        }
        head.push('\n');
        head.push_str(&self.markdown);
        if !self.markdown.ends_with('\n') {
            head.push('\n');
        }
        head
    }
}

#[expect(
    clippy::ref_option,
    reason = "serde serialize_with for Option fields passes &Option<T>"
)]
fn serialize_opt_timestamp<S>(
    value: &Option<Timestamp>,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    match value {
        Some(instant) => crate::shared::rfc3339_or_naive::serialize(instant, serializer),
        None => serializer.serialize_none(),
    }
}

/// One post comment from `OpenAPI` `GET …/posts/{id}/comments`.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default)]
#[serde(rename_all(deserialize = "PascalCase", serialize = "snake_case"))]
pub(crate) struct PostComment {
    pub(crate) id: u64,
    pub(crate) body: String,
    pub(crate) author: String,
    pub(crate) author_url: String,
    pub(crate) face_url: String,
    pub(crate) floor: u64,
    #[serde(with = "crate::shared::rfc3339_or_naive")]
    pub(crate) date_added: Timestamp,
}

impl PostComment {
    pub(crate) fn into_format(self) -> String {
        format!(
            "#{floor} [{author}] {body} ({time}) [#{id}]",
            floor = self.floor,
            author = self.author.bright_cyan(),
            body = self.body,
            time = self.date_added,
            id = self.id.bright_green(),
        )
    }
}

/// `OpenAPI` create-comment request body.
#[derive(Debug, Serialize)]
pub(crate) struct CreateCommentBody {
    pub(crate) body: String,
}

/// JSON success when the create API returns a comment id.
#[derive(Debug, Serialize)]
pub(crate) struct CommentCreatedId {
    pub(crate) id: u64,
}

/// JSON success when the create API returns no id (empty / opaque body).
#[derive(Debug, Serialize)]
pub(crate) struct CommentCreatedFlag {
    pub(crate) created: bool,
}

pub(crate) struct PostContent {
    pub(crate) info: PostInfo,
    pub(crate) content: String,
}

impl PostContent {
    pub(crate) fn into_format(self) -> Result<String> {
        let body = html_to_markdown(&self.content)?;

        Ok(format!(
            "{header}{body}{footer}",
            header = self.info.as_markdown_header(),
            footer = self.info.as_markdown_foot()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = r#"[
    {
        "Id": 19276632,
        "Title": "Android 模拟器root权限",
        "Url": "https://www.cnblogs.com/linga/p/19276632",
        "Description": "前置： adb",
        "Author": "咕咚!",
        "BlogApp": "linga",
        "Avatar": "https://pic.cnblogs.com/face/1284904/20180727165140.png",
        "PostDate": "2025-11-27T11:32:00",
        "ViewCount": 83,
        "CommentCount": 0,
        "DiggCount": 0
    }
]"#;

    #[test]
    fn test_parse() {
        let a: Vec<PostInfo> = serde_json::from_str(A).unwrap();
        assert_eq!(a[0].id, 19_276_632);
    }

    #[test]
    fn post_info_json_is_snake_case_with_offset() {
        let a: Vec<PostInfo> = serde_json::from_str(A).unwrap();
        let v = serde_json::to_value(&a[0]).unwrap();
        assert_eq!(v["id"], 19_276_632);
        assert!(v.get("Id").is_none());
        let date = v["post_date"].as_str().unwrap();
        assert!(date.contains("+08:00"), "{date}");
        assert!(date.starts_with("2025-11-27T11:32:00"), "{date}");
    }

    const COMMENT_JSON: &str = r#"[
  {
    "Id": 9,
    "Body": "nice post",
    "Author": "Ada",
    "AuthorUrl": "https://www.cnblogs.com/ada",
    "FaceUrl": "https://pic.cnblogs.com/face.png",
    "Floor": 1,
    "DateAdded": "2026-01-02T03:04:05"
  }
]"#;

    #[test]
    fn post_comment_json_is_snake_case_with_offset() {
        let comments: Vec<PostComment> = serde_json::from_str(COMMENT_JSON).unwrap();
        assert_eq!(comments[0].id, 9);
        assert_eq!(comments[0].floor, 1);
        let v = serde_json::to_value(&comments[0]).unwrap();
        assert!(v.get("Id").is_none());
        assert_eq!(v["body"], "nice post");
        let date = v["date_added"].as_str().unwrap();
        assert!(date.contains("+08:00"), "{date}");
        assert!(date.starts_with("2026-01-02T03:04:05"), "{date}");
    }
}
