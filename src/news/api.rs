use serde::Serialize;

use super::model::NewsInfo;
use crate::shared::error::Result;
use crate::shared::http::ApiClient;
use crate::shared::urls;

pub(crate) async fn list_news(
    c: &ApiClient,
    page: impl Serialize + Send + Sync,
) -> Result<Vec<NewsInfo>> {
    let url = format!("{}/NewsItems", urls::openapi_base());
    c.get(url).query(&page).json_body().await
}
