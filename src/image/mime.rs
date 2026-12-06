//! Hand-written image extension → MIME map (no external mime crate).

use std::path::Path;

use crate::shared::error::{Error, Result};

/// Map a file path's extension to a supported image MIME type.
///
/// Allowed: `png`, `jpg`, `jpeg`, `gif`, `webp`, `svg`. Anything else → Usage.
pub(crate) fn mime_from_path(path: &Path) -> Result<&'static str> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| {
            Error::Usage(
                "image upload requires a file extension (png/jpg/jpeg/gif/webp/svg)".into(),
            )
        })?;
    mime_from_extension(&ext)
}

pub(crate) fn mime_from_extension(ext: &str) -> Result<&'static str> {
    match ext {
        "png" => Ok("image/png"),
        "jpg" | "jpeg" => Ok("image/jpeg"),
        "gif" => Ok("image/gif"),
        "webp" => Ok("image/webp"),
        "svg" => Ok("image/svg+xml"),
        other => Err(Error::Usage(format!(
            "unsupported image type '.{other}' (allowed: png/jpg/jpeg/gif/webp/svg)"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn maps_supported_extensions() {
        assert_eq!(mime_from_path(Path::new("a.PNG")).unwrap(), "image/png");
        assert_eq!(mime_from_path(Path::new("a.jpg")).unwrap(), "image/jpeg");
        assert_eq!(mime_from_path(Path::new("a.JPEG")).unwrap(), "image/jpeg");
        assert_eq!(mime_from_path(Path::new("a.gif")).unwrap(), "image/gif");
        assert_eq!(mime_from_path(Path::new("a.webp")).unwrap(), "image/webp");
        assert_eq!(mime_from_path(Path::new("a.svg")).unwrap(), "image/svg+xml");
    }

    #[test]
    fn rejects_unsupported_and_missing_ext() {
        let bmp = mime_from_path(Path::new("a.bmp")).unwrap_err();
        assert!(matches!(bmp, Error::Usage(_)));
        assert_eq!(bmp.exit_code(), 2);

        let noext = mime_from_path(Path::new("noext")).unwrap_err();
        assert!(matches!(noext, Error::Usage(_)));

        let tiff = mime_from_path(&PathBuf::from("dir/x.tiff")).unwrap_err();
        assert!(matches!(tiff, Error::Usage(_)));
    }
}
