use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};

use crate::shared::config::Cache;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "PascalCase", serialize = "snake_case"))]
pub(crate) struct UserInfo {
    pub(crate) user_id: String,
    #[serde(rename(deserialize = "SpaceUserID", serialize = "space_user_id"))]
    pub(crate) space_user_id: u64,
    pub(crate) account_id: u64,
    pub(crate) blog_id: u64,
    pub(crate) display_name: String,
    pub(crate) face: String,
    pub(crate) avatar: String,
    pub(crate) seniority: String,
    pub(crate) blog_app: String,
    pub(crate) following_count: u64,
    pub(crate) follower_count: u64,
    pub(crate) is_vip: bool,
    pub(crate) joined: String,
}

impl From<UserInfo> for Cache {
    fn from(value: UserInfo) -> Self {
        Self {
            id: value.account_id,
            blog_id: value.blog_id,
            blog_app: value.blog_app,
            username: value.display_name,
            token: String::new(),
        }
    }
}

impl Cache {
    /// Copy profile fields from API user info; leave the `OpenAPI` token unchanged.
    pub(crate) fn apply_user_info(&mut self, user: &UserInfo) {
        self.apply_user_profile(
            user.account_id,
            user.blog_id,
            user.blog_app.clone(),
            user.display_name.clone(),
        );
    }
}

impl UserInfo {
    /// Shared human-mode formatting for user profile fields.
    pub(crate) fn format_user_info(&self) -> String {
        let mut info = Vec::new();

        info.push(if self.is_vip {
            format!("{}[VIP]", self.display_name).red().to_string()
        } else {
            self.display_name.clone().blue().to_string()
        });

        info.push(format!("ID: {}", self.account_id));
        info.push(format!("Joined: {}", self.joined));
        info.push(format!("Blog: https://www.cnblogs.com/{}", self.blog_app));
        info.push("Stats".into());
        info.push(format!("|- Following: {} ", self.following_count));
        info.push(format!("|- Followers: {} ", self.follower_count));
        if !self.seniority.is_empty() {
            info.push(format!("`- Seniority: {}", self.seniority));
        }
        info.join("\n")
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "PascalCase", serialize = "snake_case"))]
pub(crate) struct FollowInfo {
    pub(crate) alias: String,
    pub(crate) space_user_id: u64,
    pub(crate) display_name: String,
    pub(crate) blog_app: Option<String>,
}

impl FollowInfo {
    pub(crate) fn as_format(&self) -> String {
        format!(
            "{name}   [#{id}]   [{blog}]",
            name = self.display_name.bright_blue(),
            id = self.space_user_id.bright_green(),
            blog = self
                .blog_app
                .as_ref()
                .map_or("no blog".red().to_string(), |app| format!(
                    "https://www.cnblogs.com/{app}"
                )
                .blue()
                .to_string())
        )
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "PascalCase", serialize = "snake_case"))]
pub(crate) struct UserFollow {
    pub(crate) items: Vec<FollowInfo>,
    pub(crate) total_count: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_info_json_is_snake_case() {
        let user = UserInfo {
            user_id: "u".into(),
            space_user_id: 1,
            account_id: 2,
            blog_id: 3,
            display_name: "Ada".into(),
            face: String::new(),
            avatar: String::new(),
            seniority: String::new(),
            blog_app: "ada".into(),
            following_count: 4,
            follower_count: 5,
            is_vip: false,
            joined: "2020-01-01".into(),
        };
        let v = serde_json::to_value(&user).unwrap();
        assert!(v.get("display_name").is_some());
        assert!(v.get("DisplayName").is_none());
        assert_eq!(v["space_user_id"], 1);
    }
}
