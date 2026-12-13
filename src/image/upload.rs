//! Upload an image with `POST /posts/body/images` (multipart field `image`).

use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use crate::shared::error::{Error, Result};

use super::mime::mime_from_path;

/// Per-request timeout for image upload.
pub(crate) const UPLOAD_TIMEOUT: Duration = Duration::from_secs(120);

/// Max image size before upload (10 MiB).
pub(crate) const MAX_IMAGE_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct UploadJson {
    pub(crate) url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreparedUpload {
    pub(crate) name: String,
    pub(crate) mime: &'static str,
    pub(crate) size: u64,
}

/// Validate path (MIME + size) without reading file bytes (dry-run safe).
pub(crate) fn prepare_upload_meta(path: &Path) -> Result<PreparedUpload> {
    let mime = mime_from_path(path)?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .ok_or_else(|| Error::Usage("image path must include a file name".into()))?
        .to_owned();

    let meta = std::fs::metadata(path)
        .map_err(|err| Error::Io(format!("failed to stat image {}: {err}", path.display())))?;
    if !meta.is_file() {
        return Err(Error::Usage(format!(
            "image path is not a regular file: {}",
            path.display()
        )));
    }
    let size = meta.len();
    if size > MAX_IMAGE_BYTES {
        return Err(Error::Usage(format!(
            "image is {size} bytes; max allowed is {MAX_IMAGE_BYTES} bytes (10 MiB)"
        )));
    }

    Ok(PreparedUpload { name, mime, size })
}

pub(crate) fn read_image_bytes(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path)
        .map_err(|err| Error::Io(format!("failed to read image {}: {err}", path.display())))
}

pub(crate) fn upload_file_name(mime: &str) -> &'static str {
    match mime {
        "image/png" => "image.png",
        "image/jpeg" => "image.jpg",
        "image/gif" => "image.gif",
        "image/webp" => "image.webp",
        "image/svg+xml" => "image.svg",
        _ => "image.bin",
    }
}

pub(crate) fn dry_run_body(prepared: &PreparedUpload) -> Value {
    json!({
        "field": "image",
        "file_name": upload_file_name(prepared.mime),
        "mime": prepared.mime,
        "size": prepared.size,
    })
}

pub(crate) fn multipart_form(
    prepared: &PreparedUpload,
    bytes: Vec<u8>,
) -> Result<reqwest::multipart::Form> {
    let file_name = upload_file_name(prepared.mime);
    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name(file_name)
        .mime_str(prepared.mime)
        .map_err(|err| Error::Usage(format!("invalid image content type: {err}")))?;
    Ok(reqwest::multipart::Form::new().part("image", part))
}

pub(crate) fn parse_upload_url(text: &str) -> Result<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(Error::Decode("image upload response was empty".into()));
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if let Some(url) = value.as_str() {
            return non_empty_url(url);
        }
        if let Some(url) = value.get("url").and_then(Value::as_str) {
            return non_empty_url(url);
        }
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Ok(trimmed.trim_matches('"').to_owned());
    }
    Err(Error::Decode(
        "image upload response did not include a URL".into(),
    ))
}

fn non_empty_url(url: &str) -> Result<String> {
    if url.is_empty() {
        Err(Error::Decode("image upload URL was empty".into()))
    } else {
        Ok(url.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_string_url() {
        let url = parse_upload_url(r#""https://img.example/x.png""#).unwrap();
        assert_eq!(url, "https://img.example/x.png");
    }

    #[test]
    fn dry_run_body_has_no_bytes() {
        let prepared = PreparedUpload {
            name: "shot.png".into(),
            mime: "image/png",
            size: 12,
        };
        let body = dry_run_body(&prepared);
        assert_eq!(body["file_name"], "image.png");
        assert_eq!(body["mime"], "image/png");
        assert!(body.get("bits").is_none());
    }
}
