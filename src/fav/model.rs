// "WzLinkId": 5262184,
//         "Title": "MongoDB数据库 - suoning - 博客园",
//         "LinkUrl": "https://www.cnblogs.com/suoning/p/6759367.html#3682005",
//         "Summary": "",
//         "Tags": [],
//         "DateAdded": "2019-04-05T23:33:05.263",
//         "FromCNBlogs": true

use jiff::civil::DateTime;
use owo_colors::OwoColorize;
use serde::Deserialize;

use crate::shared::error::Result;
use crate::shared::timer::DateFormatExt;

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
#[serde(default)]
pub(crate) struct FavInfo {
    pub(crate) wz_link_id: u64,
    pub(crate) title: String,
    pub(crate) link_url: String,
    pub(crate) summary: Option<String>,
    pub(crate) tags: Vec<String>,
    pub(crate) date_added: DateTime,
    pub(crate) from_c_n_blogs: bool,
}

impl FavInfo {
    pub(crate) fn into_format(self) -> Result<String> {
        Ok(format!(
            "{title}   [#{id}][收藏@ {date}]\n{link}\n",
            title = self.title.bold().cyan(),
            id = self.wz_link_id.bright_green(),
            date = self.date_added.as_time_age()?,
            link = self.link_url.blue(),
        ))
    }
}
