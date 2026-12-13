use super::model::{UserFollow, UserInfo};
use crate::shared::error::Result;
use crate::shared::http::ApiClient;
use crate::shared::urls;

pub(crate) async fn user_info(c: &ApiClient) -> Result<UserInfo> {
    c.get(urls::user_url()).json_body().await
}

/// List followers.
///
/// `page` — query with `pageIndex` / `pageSize`.
pub(crate) async fn user_followers(
    c: &ApiClient,
    page: impl serde::Serialize + Send + Sync,
) -> Result<UserFollow> {
    c.get(urls::user_followers_url())
        .query(&page)
        .json_body()
        .await
}

/// List following.
///
/// `page` — query with `pageIndex` / `pageSize`.
pub(crate) async fn user_following(
    c: &ApiClient,
    page: impl serde::Serialize + Send + Sync,
) -> Result<UserFollow> {
    c.get(urls::user_following_url())
        .query(&page)
        .json_body()
        .await
}
