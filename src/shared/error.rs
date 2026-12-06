//! Typed CLI errors and process exit codes.
//!
//! JSON error bodies are added in a later architecture PR; this module only
//! defines kinds, Display text, and exit codes.

use std::process::ExitCode;

use thiserror::Error;

/// Alias used across the crate once call sites migrate off bare `anyhow`.
pub(crate) type Result<T> = std::result::Result<T, Error>;

/// Stable error kinds for the agent-facing CLI contract.
#[derive(Debug, Error)]
#[expect(
    clippy::error_impl_error,
    reason = "CLI Error type intentionally implements std::error::Error via thiserror"
)]
pub(crate) enum Error {
    /// Bad arguments or validation the user can fix without retrying the API.
    #[error("{0}")]
    Usage(String),

    /// Missing/invalid credentials or HTTP 401-class auth failures.
    #[error("{0}")]
    Auth(String),

    /// Resource does not exist (e.g. HTTP 404).
    #[error("{0}")]
    NotFound(String),

    /// Other HTTP/business failures, or as-yet-unclassified `anyhow` errors.
    #[error("{message}")]
    Api {
        message: String,
        status: Option<u16>,
    },

    /// Local filesystem / home-dir / terminal I/O.
    #[error("{0}")]
    Io(String),

    /// JSON, HTML→Markdown, or timestamp parse failures.
    #[error("{0}")]
    Decode(String),
}

impl Error {
    pub(crate) const fn exit_code(&self) -> u8 {
        match self {
            Self::Usage(_) => 2,
            Self::Auth(_) => 3,
            Self::NotFound(_) => 4,
            Self::Api { .. } => 5,
            Self::Io(_) => 6,
            Self::Decode(_) => 7,
        }
    }

    pub(crate) fn process_exit_code(&self) -> ExitCode {
        ExitCode::from(self.exit_code())
    }
}

impl From<anyhow::Error> for Error {
    fn from(err: anyhow::Error) -> Self {
        // Catch-all: unclassified anyhow → Api (exit 5).
        // `{err:#}` keeps the full context chain for stderr.
        Self::Api {
            message: format!("{err:#}"),
            status: None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Self::Decode(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn exit_code_usage() {
        assert_eq!(Error::Usage("x".into()).exit_code(), 2);
    }

    #[test]
    fn exit_code_auth() {
        assert_eq!(Error::Auth("x".into()).exit_code(), 3);
    }

    #[test]
    fn exit_code_not_found() {
        assert_eq!(Error::NotFound("x".into()).exit_code(), 4);
    }

    #[test]
    fn exit_code_api() {
        assert_eq!(
            Error::Api {
                message: "x".into(),
                status: Some(400),
            }
            .exit_code(),
            5
        );
        assert_eq!(
            Error::Api {
                message: "x".into(),
                status: None,
            }
            .exit_code(),
            5
        );
    }

    #[test]
    fn exit_code_io() {
        assert_eq!(Error::Io("x".into()).exit_code(), 6);
    }

    #[test]
    fn exit_code_decode() {
        assert_eq!(Error::Decode("x".into()).exit_code(), 7);
    }

    #[test]
    fn anyhow_maps_to_api_catch_all() {
        let err = Error::from(anyhow::anyhow!("opaque"));
        assert_eq!(err.exit_code(), 5);
        assert!(matches!(err, Error::Api { status: None, .. }));
    }

    #[test]
    fn anyhow_preserves_context_chain() {
        let err = Error::from(anyhow::anyhow!("root").context("outer"));
        match err {
            Error::Api {
                message,
                status: None,
            } => {
                assert!(message.contains("outer"), "{message}");
                assert!(message.contains("root"), "{message}");
            }
            other => panic!("expected Api catch-all, got {other:?}"),
        }
    }
}
