use jiff::Timestamp;
use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};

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
            format!("[views: {}]", self.view_count)
        } else {
            String::new()
        };

        let comment_count = if self.comment_count != 0 {
            format!("[comments: {}]", self.comment_count)
        } else {
            String::new()
        };

        let digg_count = if self.digg_count != 0 {
            format!("[diggs: {}]", self.digg_count)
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
}

/// JSON shape for `post show --json` (`OpenAPI` body path).
#[derive(Debug, Serialize)]
pub(crate) struct PostShowJson {
    pub(crate) id: u64,
    pub(crate) markdown: String,
}

/// One row from the write API `GET /posts/list` `postList`.
///
/// `category_ids` / `tags` are omitted unless present in the list payload or
/// filled by `post list --with-taxonomies` (via `GET /posts/{id}`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct WritePostSummary {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) url: String,
    pub(crate) is_draft: bool,
    pub(crate) is_published: bool,
    pub(crate) is_markdown: bool,
    pub(crate) access_permission: i64,
    pub(crate) view_count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) date_published: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) date_updated: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) category_ids: Option<Vec<i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tags: Option<Vec<String>>,
}

impl WritePostSummary {
    pub(crate) fn into_format(self) -> String {
        let state = if self.is_draft { "draft" } else { "published" };
        let mut line = format!(
            "[#{id}] [{state}] {title}",
            id = self.id.bright_green(),
            state = state.bright_cyan(),
            title = self.title.bold().bright_magenta(),
        );
        if let Some(category_ids) = &self.category_ids
            && !category_ids.is_empty()
        {
            let ids = category_ids
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",");
            line.push_str(" [cats:");
            line.push_str(&ids);
            line.push(']');
        }
        if let Some(tags) = &self.tags
            && !tags.is_empty()
        {
            line.push_str(" [tags:");
            line.push_str(&tags.join(","));
            line.push(']');
        }
        line
    }
}

/// Page wrapper for an authenticated write-API post list.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct WritePostPage {
    pub(crate) items: Vec<WritePostSummary>,
    pub(crate) page_index: u64,
    pub(crate) page_size: u64,
    pub(crate) total_count: u64,
}

/// JSON shape for `post show --full` (`GET /posts/{id}` → `blogPost` + `myConfig`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct PostFullJson {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) url: String,
    /// Explicit post summary (write-API `description`). Public `post list`
    /// `description` uses this when non-empty; otherwise the auto summary.
    pub(crate) description: String,
    /// Server-generated summary (write-API `autoDesc`). Read-only.
    pub(crate) auto_description: String,
    pub(crate) post_body: String,
    pub(crate) category_ids: Vec<i64>,
    pub(crate) tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) site_category_id: Option<i64>,
    /// Whether the post is currently submitted to the homepage candidate area.
    pub(crate) in_site_candidate: bool,
    pub(crate) is_markdown: bool,
    pub(crate) is_draft: bool,
    pub(crate) access_permission: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) my_config: Option<MyConfigJson>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct MyConfigJson {
    pub(crate) can_in_site_candidate: bool,
    pub(crate) no_site_candidate_msg: String,
    pub(crate) can_in_site_home: bool,
    pub(crate) no_site_home_msg: String,
}

impl PostFullJson {
    pub(crate) fn into_human(&self) -> String {
        let state = if self.is_draft { "draft" } else { "published" };
        let mut head = format!(
            "id: {id}\ntitle: {title}\nstatus: {state}\n",
            id = self.id,
            title = self.title,
        );
        if !self.description.is_empty() {
            head.push_str("description: ");
            head.push_str(&self.description);
            head.push('\n');
        }
        if !self.auto_description.is_empty() {
            head.push_str("auto_description: ");
            head.push_str(&self.auto_description);
            head.push('\n');
        }
        if !self.category_ids.is_empty() {
            let ids = self
                .category_ids
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            head.push_str("category_ids: ");
            head.push_str(&ids);
            head.push('\n');
        }
        if !self.tags.is_empty() {
            head.push_str("tags: ");
            head.push_str(&self.tags.join(", "));
            head.push('\n');
        }
        if let Some(site_category_id) = self.site_category_id {
            head.push_str("site_category_id: ");
            head.push_str(&site_category_id.to_string());
            head.push('\n');
        }
        head.push_str("in_site_candidate: ");
        head.push_str(if self.in_site_candidate {
            "true"
        } else {
            "false"
        });
        head.push('\n');
        if !self.url.is_empty() {
            head.push_str("url: ");
            head.push_str(&self.url);
            head.push('\n');
        }
        head.push('\n');
        head.push_str(&self.post_body);
        if !self.post_body.ends_with('\n') {
            head.push('\n');
        }
        head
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

#[cfg(test)]
mod tests {
    use super::*;

    // CJK allow-list (#41): OpenAPI-shaped fixture with server content literals.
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
