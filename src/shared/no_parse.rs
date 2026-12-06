use owo_colors::OwoColorize;
use serde::Deserialize;

use crate::shared::error::{Error, Result};

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct NoParseResult {
    #[serde(skip)]
    pub(crate) status_code: u16,
    #[serde(skip)]
    pub(crate) is_success: bool,
    // pub(crate) target_site: String,
    pub(crate) message: String,
    // pub(crate) data: String,
    // pub(crate) inner_exception: String,
    // pub(crate) help_link: String,
    // pub(crate) source: String,
    // pub(crate) h_result: u64,
    // pub(crate) stack_trace: String,
}

impl NoParseResult {
    /// Success line for stdout, or typed `Error::Api` with HTTP status (Auth/NotFound mapping is PR 3).
    pub(crate) fn into_success_line(self) -> Result<String> {
        if self.is_success {
            Ok(format!(
                "[{info}] {status_code}",
                info = "Ok".bright_green(),
                status_code = self.status_code,
            ))
        } else {
            Err(self.into_api_error())
        }
    }

    pub(crate) fn into_api_error(self) -> Error {
        let message = if self.message.is_empty() {
            format!("HTTP {}", self.status_code)
        } else {
            self.message
        };
        Error::Api {
            message,
            status: Some(self.status_code),
        }
    }
}
