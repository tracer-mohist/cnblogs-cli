use jiff::Timestamp;
use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};

use crate::shared::error::Result;
use crate::shared::timer::DateFormatExt;

#[derive(Debug, Deserialize, Serialize, Default)]
#[serde(rename_all(deserialize = "PascalCase", serialize = "snake_case"))]
pub(crate) struct NewsInfo {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) summary: String,
    pub(crate) topic_id: u64,
    pub(crate) topic_icon: Option<String>,
    pub(crate) view_count: u64,
    pub(crate) comment_count: u64,
    pub(crate) digg_count: u64,
    #[serde(with = "crate::shared::rfc3339_or_naive")]
    pub(crate) date_added: Timestamp,
}

impl NewsInfo {
    pub(crate) fn into_format(self) -> Result<String> {
        Ok(format!(
            "{title}\n{summary}\n[#{id}][posted@ {date}][views: {vc}][comments: {cc}][diggs: {dc}]\n",
            title = self.title.bold().cyan(),
            summary = self.summary,
            id = self.id.bright_green(),
            date = self.date_added.as_time_age()?,
            vc = self.view_count,
            cc = self.comment_count,
            dc = self.digg_count,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse() {
        let a = r#"{
                "Id": 813264,
                "Title": "title",
                "Summary": "summary",
                "TopicId": 570,
                "TopicIcon": "https://example.com/icon.png",
                "ViewCount": 37,
                "CommentCount": 0,
                "DiggCount": 2,
                "DateAdded": "2026-01-20T15:40:00+08:00"
            }"#;

        let aa: NewsInfo = serde_json::from_str(a).unwrap();
        assert_eq!(aa.id, 813_264);
    }

    #[test]
    fn news_info_json_is_snake_case() {
        let a = r#"{
                "Id": 813264,
                "Title": "title",
                "Summary": "summary",
                "TopicId": 570,
                "TopicIcon": null,
                "ViewCount": 37,
                "CommentCount": 0,
                "DiggCount": 2,
                "DateAdded": "2026-01-20T15:40:00+08:00"
            }"#;
        let news: NewsInfo = serde_json::from_str(a).unwrap();
        let v = serde_json::to_value(&news).unwrap();
        assert_eq!(v["id"], 813_264);
        assert!(v.get("Id").is_none());
        assert!(v["date_added"].as_str().unwrap().contains("+08:00"));
    }
}
