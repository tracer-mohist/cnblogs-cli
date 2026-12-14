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
    let text = match c.get(url).text().await {
        Ok(text) => text,
        Err(err) => return Err(map_rejected_post_http(id, err)),
    };
    decode_post_body(id, &text)
}

/// Load write-API `GET /posts/{id}` text. HTTP 400 maps to not found; 500 does not.
pub(crate) async fn show_post_full_text(c: &ApiClient, id: u64) -> Result<String> {
    match write_get_text(c, &format!("posts/{id}")).await {
        Ok(text) => Ok(text),
        Err(err) => Err(map_rejected_post_http(id, err)),
    }
}

/// HTTP 400 for a post id is treated as not found. HTTP 500 is left as `api`
/// so callers can confirm absence via the other show endpoint before mapping.
fn map_rejected_post_http(id: u64, err: Error) -> Error {
    match err {
        Error::Api {
            status: Some(400), ..
        } => Error::NotFound(format!("post {id} not found")),
        other => other,
    }
}

/// True when write `GET /posts/{id}` shows the post is missing (404/400, empty,
/// `null`, or JSON without a `blogPost`). Non-JSON bodies and other errors do
/// not confirm absence.
pub(crate) async fn confirm_absent_via_write(c: &ApiClient, id: u64) -> bool {
    match write_get_text(c, &format!("posts/{id}")).await {
        Err(
            Error::NotFound(_)
            | Error::Api {
                status: Some(400), ..
            },
        ) => true,
        Err(_) => false,
        Ok(text) => write_body_confirms_absent(&text),
    }
}

fn write_body_confirms_absent(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return true;
    }
    match serde_json::from_str::<Value>(trimmed) {
        Ok(value) => value.get("blogPost").is_none_or(Value::is_null),
        Err(_) => false,
    }
}

/// True when `OpenAPI` `GET …/blogposts/{id}/body` shows the post is missing
/// (404/400, empty, or JSON `null`). A present HTML string body, non-JSON
/// garbage, and other HTTP errors do not confirm absence.
pub(crate) async fn confirm_absent_via_openapi(c: &ApiClient, id: u64) -> bool {
    let url = format!("{}/{id}/body", urls::blog_post_prefix());
    match c.get(url).text().await {
        Err(
            Error::NotFound(_)
            | Error::Api {
                status: Some(400), ..
            },
        ) => true,
        Err(_) => false,
        Ok(text) => {
            let trimmed = text.trim();
            trimmed.is_empty() || trimmed == "null"
        }
    }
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

pub(crate) async fn write_get_text(c: &ApiClient, path: &str) -> Result<String> {
    c.get(urls::write_url(path)).text().await
}

pub(crate) async fn write_post_json(c: &ApiClient, body: &Value) -> Result<String> {
    c.post(urls::write_url("posts")).json(body).text().await
}

pub(crate) async fn write_delete_post(c: &ApiClient, id: u64) -> Result<u16> {
    c.delete(urls::write_url(&format!("posts/{id}")))
        .status()
        .await
}

/// Category id + title pairs for resolving `--category` names.
pub(crate) async fn write_category_titles(c: &ApiClient) -> Result<Vec<(i64, String)>> {
    let text = c
        .get(urls::write_url("v2/blog-category-types/1/categories"))
        .text()
        .await?;
    parse_category_titles(&text)
}

pub(crate) fn parse_category_titles(text: &str) -> Result<Vec<(i64, String)>> {
    let value: Value = serde_json::from_str(text.trim())?;
    let items = if let Some(list) = value.as_array() {
        list
    } else {
        value
            .get("categories")
            .and_then(Value::as_array)
            .ok_or_else(|| Error::Decode("category list missing categories array".into()))?
    };
    let mut out = Vec::new();
    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let Some(id) = json_i64(obj.get("categoryId")).or_else(|| json_i64(obj.get("id"))) else {
            continue;
        };
        let title = obj
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        out.push((id, title));
    }
    Ok(out)
}

fn json_i64(node: Option<&Value>) -> Option<i64> {
    let value = node?;
    value
        .as_i64()
        .or_else(|| value.as_u64().and_then(|n| i64::try_from(n).ok()))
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

    #[test]
    fn http_400_maps_to_not_found() {
        let err = map_rejected_post_http(
            99,
            Error::Api {
                message: "Bad Request".into(),
                status: Some(400),
            },
        );
        match err {
            Error::NotFound(message) => assert_eq!(message, "post 99 not found"),
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[test]
    fn http_500_stays_api() {
        let err = map_rejected_post_http(
            99,
            Error::Api {
                message: "Internal Server Error".into(),
                status: Some(500),
            },
        );
        match err {
            Error::Api {
                message,
                status: Some(500),
            } => assert_eq!(message, "Internal Server Error"),
            other => panic!("expected Api 500, got {other:?}"),
        }
    }

    #[test]
    fn write_empty_null_or_missing_blog_post_confirms_absent() {
        assert!(write_body_confirms_absent(""));
        assert!(write_body_confirms_absent("null"));
        assert!(write_body_confirms_absent("{}"));
        assert!(write_body_confirms_absent(r#"{"blogPost":null}"#));
        assert!(!write_body_confirms_absent(r#"{"blogPost":{"id":1}}"#));
        assert!(!write_body_confirms_absent("undefined"));
        assert!(!write_body_confirms_absent("<html>"));
    }
}
