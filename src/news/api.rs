use anyhow::Result;
use reqwest::{Client, Response};
use serde::Serialize;

use super::model::NewsInfo;
use crate::shared::anyhow_result::IntoAnyhowResult;
use crate::shared::urls::OPENAPI;

pub(crate) async fn list_news(
    c: &Client,
    page: impl Serialize + Send + Sync,
) -> Result<Vec<NewsInfo>> {
    raw_list_news(c, page)
        .await?
        .json()
        .await
        .into_anyhow_result()
}

pub(crate) async fn raw_list_news(
    c: &Client,
    page: impl Serialize + Send + Sync,
) -> Result<Response> {
    let url = format!("{}/{}", OPENAPI, "NewsItems");
    c.get(url).query(&page).send().await.into_anyhow_result()
}
