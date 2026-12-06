pub(crate) mod fav;
pub(crate) mod ing;
pub(crate) mod news;
pub(crate) mod post;
pub(crate) mod user;

use owo_colors::OwoColorize;
use serde::Deserialize;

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
    pub(crate) fn into_format(self) -> String {
        if self.is_success {
            format!(
                "[{info}] {status_code}",
                info = "Ok".bright_green(),
                status_code = self.status_code,
            )
        } else {
            format!(
                "[{info}] {status_code}: {msg}",
                info = "Error".red(),
                status_code = self.status_code,
                msg = self.message
            )
        }
    }
}
