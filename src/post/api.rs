use serde::Serialize;
use serde_json::Value;

use super::model::{CreateCommentBody, PostComment, PostInfo};
use crate::shared::error::{Error, Result};
use crate::shared::http::ApiClient;
use crate::shared::urls;

pub(crate) async fn list_someone_post(
    c: &ApiClient,
    blog_app: &str,
    params: impl Serialize + Send + Sync,
) -> Result<Vec<PostInfo>> {
    let url = format!("{}/{blog_app}/posts", urls::post_prefix());
    c.get(url).query(&params).json_body().await
}

pub(crate) async fn show_post_body(c: &ApiClient, id: u64) -> Result<String> {
    let url = format!("{}/{id}/body", urls::blog_post_prefix());
    let text = c.get(url).text().await?;
    decode_post_body(id, &text)
}

/// `GET /api/blogposts/{id}/body` returns HTTP 200 with an empty body or JSON
/// `null` when the id does not exist. That is not found, not a decode error.
fn decode_post_body(id: u64, text: &str) -> Result<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Err(Error::NotFound(format!("post {id} not found")));
    }
    // A present post is a JSON-encoded HTML string.
    serde_json::from_str(trimmed).map_err(|err| Error::Decode(err.to_string()))
}

/// List comments for a post (`GET …/posts/{id}/comments`).
pub(crate) async fn list_comments(
    c: &ApiClient,
    blog_app: &str,
    post_id: u64,
    params: impl Serialize + Send + Sync,
) -> Result<Vec<PostComment>> {
    c.get(comments_url(blog_app, post_id))
        .query(&params)
        .json_body()
        .await
}

/// Absolute `OpenAPI` comments URL (also used for dry-run `target`).
pub(crate) fn comments_url(blog_app: &str, post_id: u64) -> String {
    format!(
        "{}/{blog_app}/posts/{post_id}/comments",
        urls::post_prefix()
    )
}

/// Create a post comment. Returns the new comment id when the API body includes one.
pub(crate) async fn create_comment(
    c: &ApiClient,
    blog_app: &str,
    post_id: u64,
    body: &str,
) -> Result<Option<u64>> {
    let payload = CreateCommentBody {
        body: body.to_owned(),
    };
    let text = c
        .post(comments_url(blog_app, post_id))
        .json(&payload)
        .text()
        .await?;
    Ok(parse_created_comment_id(&text))
}

/// Best-effort parse of a create-comment response for a comment id.
pub(crate) fn parse_created_comment_id(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(n) = trimmed.parse::<u64>() {
        return Some(n);
    }
    let value: Value = serde_json::from_str(trimmed).ok()?;
    if let Some(n) = value.as_u64() {
        return Some(n);
    }
    value
        .get("id")
        .or_else(|| value.get("Id"))
        .and_then(Value::as_u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_or_null_body_is_not_found() {
        for body in ["", "   ", "null", "  null\n"] {
            let err = decode_post_body(42, body).unwrap_err();
            match err {
                Error::NotFound(message) => assert_eq!(message, "post 42 not found"),
                other => panic!("expected NotFound, got {other:?}"),
            }
        }
    }

    #[test]
    fn json_string_body_decodes_html() {
        let html = decode_post_body(7, r#"  "<p>Hi</p>"  "#).unwrap();
        assert_eq!(html, "<p>Hi</p>");
    }
}
