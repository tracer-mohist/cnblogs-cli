use jiff::Timestamp;
use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};

use crate::shared::error::Result;
use crate::shared::timer::DateFormatExt;

#[derive(Debug, Deserialize, Serialize, Default)]
#[serde(rename_all(deserialize = "PascalCase", serialize = "snake_case"))]
#[serde(default)]
pub(crate) struct FavInfo {
    pub(crate) wz_link_id: u64,
    pub(crate) title: String,
    pub(crate) link_url: String,
    pub(crate) summary: Option<String>,
    pub(crate) tags: Vec<String>,
    #[serde(with = "crate::shared::rfc3339_or_naive")]
    pub(crate) date_added: Timestamp,
    #[serde(rename(deserialize = "FromCNBlogs", serialize = "from_cnblogs"))]
    pub(crate) from_cnblogs: bool,
}

impl FavInfo {
    pub(crate) fn into_format(self) -> Result<String> {
        Ok(format!(
            "{title}   [#{id}][saved@ {date}]\n{link}\n",
            title = self.title.bold().cyan(),
            id = self.wz_link_id.bright_green(),
            date = self.date_added.as_time_age()?,
            link = self.link_url.blue(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fav_info_json_is_snake_case() {
        let raw = r#"{
            "WzLinkId": 5262184,
            "Title": "MongoDB",
            "LinkUrl": "https://www.cnblogs.com/x",
            "Summary": "",
            "Tags": [],
            "DateAdded": "2019-04-05T23:33:05.263",
            "FromCNBlogs": true
        }"#;
        let fav: FavInfo = serde_json::from_str(raw).unwrap();
        let v = serde_json::to_value(&fav).unwrap();
        assert_eq!(v["wz_link_id"], 5_262_184);
        assert_eq!(v["from_cnblogs"], true);
        assert!(v.get("FromCNBlogs").is_none());
        assert!(v["date_added"].as_str().unwrap().contains("+08:00"));
    }
}
