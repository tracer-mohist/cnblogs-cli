//! CLI `--json` success/error helpers (compact JSON, no envelope).

use std::io::Write;

use serde::Serialize;

use crate::shared::error::{Error, Result};
use crate::shared::output::Terminal;

/// Paginated list when the API exposes a total count.
#[derive(Debug, Serialize)]
pub(crate) struct Page<'a, T: Serialize> {
    pub(crate) items: &'a [T],
    pub(crate) page_index: u64,
    pub(crate) page_size: u64,
    pub(crate) total_count: u64,
}

#[derive(Debug, Serialize)]
pub(crate) struct IdBody {
    pub(crate) id: u64,
}

#[derive(Debug, Serialize)]
pub(crate) struct DeletedBody {
    pub(crate) id: u64,
    pub(crate) deleted: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct DeletedCommentBody {
    pub(crate) id: u64,
    pub(crate) comment_id: u64,
    pub(crate) deleted: bool,
}

#[derive(Debug, Serialize)]
struct ErrorBody<'a> {
    error: ErrorFields<'a>,
}

#[derive(Debug, Serialize)]
struct ErrorFields<'a> {
    code: &'static str,
    message: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<u16>,
}

impl Error {
    pub(crate) const fn code_slug(&self) -> &'static str {
        match self {
            Self::Usage(_) => "usage",
            Self::Auth(_) => "auth",
            Self::NotFound(_) => "not_found",
            Self::Api { .. } => "api",
            Self::Io(_) => "io",
            Self::Decode(_) => "decode",
        }
    }

    pub(crate) const fn http_status(&self) -> Option<u16> {
        match self {
            Self::Api { status, .. } => *status,
            _ => None,
        }
    }

    pub(crate) fn to_json_string(&self) -> String {
        let body = ErrorBody {
            error: ErrorFields {
                code: self.code_slug(),
                message: match self {
                    Self::Usage(m)
                    | Self::Auth(m)
                    | Self::NotFound(m)
                    | Self::Io(m)
                    | Self::Decode(m) => m.as_str(),
                    Self::Api { message, .. } => message.as_str(),
                },
                status: self.http_status(),
            },
        };
        // Error JSON must still be emitted if serialization fails.
        serde_json::to_string(&body).unwrap_or_else(|_| {
            "{\"error\":{\"code\":\"api\",\"message\":\"failed to serialize error\"}}".to_owned()
        })
    }
}

impl Terminal {
    /// Write one compact JSON value to stdout (success path).
    pub(crate) fn write_json<T: Serialize>(&mut self, value: &T) -> Result<()> {
        let body = serde_json::to_string(value).map_err(|err| Error::Decode(err.to_string()))?;
        writeln!(self.stdout, "{body}")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_json_includes_optional_status() {
        let with_status = Error::Api {
            message: "boom".into(),
            status: Some(500),
        }
        .to_json_string();
        let api_json: serde_json::Value = serde_json::from_str(&with_status).unwrap();
        assert_eq!(api_json["error"]["code"], "api");
        assert_eq!(api_json["error"]["status"], 500);

        let usage = Error::Usage("bad".into()).to_json_string();
        let usage_json: serde_json::Value = serde_json::from_str(&usage).unwrap();
        assert_eq!(usage_json["error"]["code"], "usage");
        assert!(usage_json["error"].get("status").is_none());
    }
}
