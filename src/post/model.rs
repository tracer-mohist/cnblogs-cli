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

/// JSON shape for `post show --json`.
#[derive(Debug, Serialize)]
pub(crate) struct PostShowJson {
    pub(crate) id: u64,
    pub(crate) markdown: String,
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
}
