pub(crate) mod html_md;
pub(crate) mod http;
pub(crate) mod rfc3339_or_naive;
pub(crate) mod strings;
pub(crate) mod timer;

use anyhow::Result;

pub(crate) trait IntoAnyhowResult<T> {
    fn into_anyhow_result(self) -> Result<T>;
}

impl<T> IntoAnyhowResult<T> for reqwest::Result<T> {
    fn into_anyhow_result(self) -> Result<T> {
        Ok(self?)
    }
}
