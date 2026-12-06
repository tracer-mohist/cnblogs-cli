use serde::Serialize;

use super::model::PostInfo;
use crate::shared::error::Result;
use crate::shared::http::ApiClient;
use crate::shared::urls::{BLOG_POST_PREFIX, POST_PREFIX};

pub(crate) async fn list_someone_post(
    c: &ApiClient,
    blog_app: &str,
    params: impl Serialize + Send + Sync,
) -> Result<Vec<PostInfo>> {
    let url = format!("{POST_PREFIX}/{blog_app}/posts");
    c.get(url).query(&params).json_body().await
}

pub(crate) async fn show_post_body(c: &ApiClient, id: u64) -> Result<String> {
    let url = format!("{BLOG_POST_PREFIX}/{id}/body");
    let text = c.get(url).text().await?;
    // API returns a JSON-encoded HTML string.
    serde_json::from_str(&text).map_err(|err| crate::shared::error::Error::Decode(err.to_string()))
}

/// 获取指定 id 的随笔评论
pub(crate) async fn list_comments(
    c: &ApiClient,
    blog_app: &str,
    id: u64,
    params: impl Serialize + Send + Sync,
) -> Result<serde_json::Value> {
    c.get(gen_comments_url(blog_app, id))
        .query(&params)
        .json_body()
        .await
}

pub(crate) async fn create_comment(
    c: &ApiClient,
    blog_app: &str,
    id: u64,
    params: impl Serialize + Send + Sync,
) -> Result<u16> {
    c.post(gen_comments_url(blog_app, id))
        .json(&params)
        .status()
        .await
}

fn gen_comments_url(blog_app: &str, id: u64) -> String {
    format!("{POST_PREFIX}/{blog_app}/posts/{id}/comments")
}
