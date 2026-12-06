use serde::Serialize;

use super::model::FavInfo;
use crate::shared::error::Result;
use crate::shared::http::ApiClient;
use crate::shared::urls::OPENAPI;

pub(crate) async fn list_bookmarks(
    c: &ApiClient,
    page: impl Serialize + Send + Sync,
) -> Result<Vec<FavInfo>> {
    let url = format!("{OPENAPI}/Bookmarks");
    c.get(url).query(&page).json_body().await
}
