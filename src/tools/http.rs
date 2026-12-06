use anyhow::Result;
use reqwest::Response;

use crate::models::NoParseResult;

#[expect(
    async_fn_in_trait,
    reason = "trait implemented for reqwest::Response with async JSON parsing"
)]
pub trait IntoNoParseResult {
    async fn into_no_parse_result(self) -> Result<NoParseResult>;
}

impl IntoNoParseResult for Response {
    async fn into_no_parse_result(self) -> Result<NoParseResult> {
        let mut res = NoParseResult::default();
        if self.status().is_success() {
            res.status_code = self.status().as_u16();
            res.is_success = self.status().is_success();
        } else {
            let status = self.status();
            res = self.json().await?;
            res.status_code = status.as_u16();
            res.is_success = status.is_success();
        }

        Ok(res)
    }
}
