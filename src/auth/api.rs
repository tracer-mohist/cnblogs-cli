use super::model::{UserFollow, UserInfo};
use crate::shared::error::Result;
use crate::shared::http::ApiClient;
use crate::shared::urls;

pub(crate) async fn user_info(c: &ApiClient) -> Result<UserInfo> {
    c.get(urls::USER).json_body().await
}

/// 获取用户粉丝列表
///
/// page - 分页参数，包含 pageIndex 和 pageSize
pub(crate) async fn user_followers(
    c: &ApiClient,
    page: impl serde::Serialize + Send + Sync,
) -> Result<UserFollow> {
    c.get(urls::USER_FOLLOWERS).query(&page).json_body().await
}

/// 获取用户关注列表
///
/// page - 分页参数，包含 pageIndex 和 pageSize
pub(crate) async fn user_following(
    c: &ApiClient,
    page: impl serde::Serialize + Send + Sync,
) -> Result<UserFollow> {
    c.get(urls::USER_FOLLOWING).query(&page).json_body().await
}
