use jiff::civil::DateTime;
use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};

use super::format::{tag_comment_count, tag_lucky, tag_public, tag_sender};
use super::strings::{ExtractAtPeople, ExtractIconAlt};
use crate::shared::error::Result;
use crate::shared::timer::DateFormatExt;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct IngInfo {
    pub(crate) id: u64,
    pub(crate) content: String,
    pub(crate) is_private: bool,
    pub(crate) is_lucky: bool,
    pub(crate) comment_count: u64,
    pub(crate) date_added: DateTime,
    pub(crate) user_alias: String,
    pub(crate) user_display_name: String,
    pub(crate) user_icon_url: String,
    pub(crate) user_id: u64,
    pub(crate) user_guid: String,
    pub(crate) send_from: u8,
    pub(crate) icons: String,
}

impl IngInfo {
    pub(crate) fn format(self) -> Result<String> {
        let content = self.content.extract_name()?;
        let icon_tag = self.icons.extract_tag()?;
        let time = self.date_added.as_time_age()?;
        Ok(format!(
            "{name}：{content}{icon_tag}{emoji:>4}{time}[#{id}]{lucky}{public}{sender}{comments}",
            name = self.user_display_name.blue(),
            content = content,
            icon_tag = icon_tag,
            emoji = "📎",
            time = time.blue(),
            id = self.id.bright_green(),
            lucky = tag_lucky(self.is_lucky),
            public = tag_public(self.is_private),
            sender = tag_sender(self.send_from),
            comments = tag_comment_count(self.comment_count)
        ))
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct IngComment {
    pub(crate) id: u64,
    pub(crate) content: String,
    pub(crate) date_added: DateTime,
    pub(crate) status_id: u64,
    pub(crate) user_alias: String,
    pub(crate) user_display_name: String,
    pub(crate) user_icon_url: String,
    pub(crate) user_id: u64,
    pub(crate) user_guid: String,
}

impl IngComment {
    pub(crate) fn format(self) -> Result<String> {
        let content = self.content.extract_name()?;
        let time = self.date_added.as_time_age()?;
        Ok(format!(
            "{name}：{content}{emoji:>4}{time}[#{id}]",
            name = self.user_display_name.blue(),
            content = content,
            emoji = "📎",
            time = time,
            id = self.id.bright_green(),
        ))
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct IngDetail {
    #[serde(flatten)]
    pub(crate) status: IngInfo,
    pub(crate) comments: Vec<IngComment>,
}

impl IngDetail {
    pub(crate) fn format(self) -> Result<String> {
        let res = format!("{}\n", self.status.format()?);

        self.comments.into_iter().try_fold(res, |mut acc, x| {
            acc = format!("{}{:>4}{}\n", acc, "", x.format()?);
            Ok(acc)
        })
    }
}
