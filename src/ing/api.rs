//! 闪存 API — all requests go through [`ApiClient`].

use serde::Serialize;
use serde_json::json;

use super::model::{IngComment, IngDetail, IngInfo};
use crate::shared::error::{Error, Result};
use crate::shared::http::ApiClient;
use crate::shared::urls::{COMMENTS_PATH, STATUS};

pub(crate) async fn get_status_with_comment(c: &ApiClient, status: IngInfo) -> Result<IngDetail> {
    if status.comment_count < 1 {
        return Ok(IngDetail {
            status,
            comments: vec![],
        });
    }
    let comments = list_comments(c, status.id).await?;
    Ok(IngDetail { status, comments })
}

pub(crate) async fn get_status(c: &ApiClient, id: u64) -> Result<IngInfo> {
    let url = format!("{STATUS}{id}");
    c.get(url).json_body().await
}

pub(crate) async fn list_comments(c: &ApiClient, id: u64) -> Result<Vec<IngComment>> {
    let url = format!("{STATUS}{id}/{COMMENTS_PATH}");
    c.get(url).json_body().await
}

pub(crate) async fn list_statuses(
    c: &ApiClient,
    path: &str,
    params: impl Serialize + Send + Sync,
) -> Result<Vec<IngInfo>> {
    let url = format!("{STATUS}@{path}");
    c.get(url).query(&params).json_body().await
}

pub(crate) async fn create_status(
    c: &ApiClient,
    content: impl Serialize + Send + Sync,
) -> Result<(u16, Option<IngInfo>)> {
    let resp = c.post(STATUS).json(&content).send().await?;
    let status = resp.status().as_u16();
    let text = resp.text().await.map_err(|err| Error::Api {
        message: err.to_string(),
        status: None,
    })?;
    if text.trim().is_empty() {
        return Ok((status, None));
    }
    let ing = serde_json::from_str(&text).map_err(|err| Error::Decode(err.to_string()))?;
    Ok((status, Some(ing)))
}

pub(crate) async fn create_comment(c: &ApiClient, id: u64, content: String) -> Result<u16> {
    let url = format!("{STATUS}{id}/{COMMENTS_PATH}");
    let body = json!({ "content": content });
    c.post(url).json(&body).status().await
}

pub(crate) async fn delete_status(c: &ApiClient, id: u64) -> Result<u16> {
    let url = format!("{STATUS}{id}");
    c.delete(url).status().await
}

pub(crate) async fn delete_status_comment(
    c: &ApiClient,
    status_id: u64,
    comment_id: u64,
) -> Result<u16> {
    let url = format!("{STATUS}{status_id}/{COMMENTS_PATH}/{comment_id}");
    c.delete(url).status().await
}
