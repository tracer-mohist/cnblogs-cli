//! Build / parse `metaWeblog.newMediaObject` payloads.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use serde_json::json;

use crate::shared::error::{Error, Result};
use crate::shared::metaweblog::RpcValue;

use super::mime::mime_from_path;

/// Per-request timeout for image upload (large base64 bodies).
pub(crate) const UPLOAD_TIMEOUT: Duration = Duration::from_secs(120);

/// Max image size before upload.
///
/// Matches the commonly reported Cnblogs `MetaWeblog` single-image limit of
/// **10 MB** (see community guides such as
/// <https://www.cnblogs.com/ningguang-ai/p/19858898> §5.4). Official RPC docs
/// do not publish a numeric cap; we enforce 10 MiB client-side.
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

pub(crate) fn new_media_params(
    username: &str,
    password: &str,
    prepared: &PreparedUpload,
    bits: Vec<u8>,
) -> Vec<RpcValue> {
    let file = RpcValue::Struct(vec![
        ("bits".into(), RpcValue::Base64(bits)),
        ("name".into(), RpcValue::String(prepared.name.clone())),
        ("type".into(), RpcValue::String(prepared.mime.to_owned())),
    ]);
    vec![
        RpcValue::String(String::new()),
        RpcValue::String(username.to_owned()),
        RpcValue::String(password.to_owned()),
        file,
    ]
}

/// Dry-run body: `bits` is `"<N bytes>"` — never embeds base64.
pub(crate) fn dry_run_body_for_upload(
    username: &str,
    password: &str,
    prepared: &PreparedUpload,
) -> serde_json::Value {
    json!({
        "blogid": "",
        "username": username,
        "password": password,
        "file": {
            "bits": format!("<{} bytes>", prepared.size),
            "name": prepared.name,
            "type": prepared.mime,
        },
    })
}

/// Parse `metaWeblog.newMediaObject` → URL string.
pub(crate) fn parse_media_url(value: &RpcValue) -> Result<String> {
    match value {
        RpcValue::String(s) if !s.is_empty() => Ok(s.clone()),
        RpcValue::Struct(members) => {
            for (name, member) in members {
                if matches!(name.as_str(), "url" | "Url" | "URL")
                    && let Some(s) = member.as_str()
                    && !s.is_empty()
                {
                    return Ok(s.to_owned());
                }
            }
            Err(Error::Decode(
                "metaWeblog.newMediaObject struct missing url".into(),
            ))
        }
        _ => Err(Error::Decode(
            "metaWeblog.newMediaObject expected url string or struct".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::write_guard::DryRunReport;
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_png(name_suffix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("cnblogs-img-{nanos}-{name_suffix}.png"))
    }

    #[test]
    fn upload_timeout_is_120s() {
        assert_eq!(UPLOAD_TIMEOUT, Duration::from_secs(120));
    }

    #[test]
    fn max_image_is_10_mib() {
        assert_eq!(MAX_IMAGE_BYTES, 10 * 1024 * 1024);
    }

    #[test]
    fn rejects_oversized_file() {
        let path = temp_png("oversize");
        let file = File::create(&path).unwrap();
        file.set_len(MAX_IMAGE_BYTES + 1).unwrap();
        drop(file);
        let err = prepare_upload_meta(&path).unwrap_err();
        drop(fs::remove_file(&path));
        assert!(matches!(err, Error::Usage(_)));
        assert_eq!(err.exit_code(), 2);
        assert!(
            err.to_string().contains("10 MiB")
                || err.to_string().contains(&MAX_IMAGE_BYTES.to_string())
        );
    }

    #[test]
    fn dry_run_bits_are_size_placeholder_not_base64() {
        let path = temp_png("dry");
        let payload = b"\x89PNG\r\n\x1a\nnot-real-but-fine";
        {
            let mut file = File::create(&path).unwrap();
            file.write_all(payload).unwrap();
            file.flush().unwrap();
        }

        let prepared = prepare_upload_meta(&path).unwrap();
        drop(fs::remove_file(&path));
        assert_eq!(
            prepared.size,
            u64::try_from(payload.len()).expect("payload fits u64")
        );
        assert_eq!(prepared.mime, "image/png");

        let body = dry_run_body_for_upload("ada", "mw-secret", &prepared);
        assert_eq!(body["file"]["bits"], format!("<{} bytes>", payload.len()));
        let report = DryRunReport::new(
            "metaWeblog.newMediaObject",
            "https://rpc.cnblogs.com/metaweblog/ada",
            body,
            &["mw-secret"],
        );
        assert_eq!(report.body["password"], "***");
        let encoded = serde_json::to_string(&report).unwrap();
        assert!(!encoded.contains("mw-secret"));
        // PNG magic must not appear as base64 in dry-run.
        assert!(!encoded.contains("iVBORw0KGgo"));
    }

    #[test]
    fn parse_url_from_struct_or_string() {
        let s = RpcValue::String("https://img.cnblogs.com/x.png".into());
        assert_eq!(
            parse_media_url(&s).unwrap(),
            "https://img.cnblogs.com/x.png"
        );
        let st = RpcValue::Struct(vec![(
            "url".into(),
            RpcValue::String("https://img.cnblogs.com/y.png".into()),
        )]);
        assert_eq!(
            parse_media_url(&st).unwrap(),
            "https://img.cnblogs.com/y.png"
        );
    }

    #[test]
    fn new_media_params_include_base64_bits() {
        let prepared = PreparedUpload {
            name: "x.png".into(),
            mime: "image/png",
            size: 2,
        };
        let params = new_media_params("ada", "secret", &prepared, b"hi".to_vec());
        assert!(matches!(
            params.get(3),
            Some(RpcValue::Struct(members))
                if members.iter().any(|(k, v)| {
                    k == "bits" && matches!(v, RpcValue::Base64(b) if b == b"hi")
                })
        ));
    }
}
