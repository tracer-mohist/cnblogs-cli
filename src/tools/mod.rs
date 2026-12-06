pub mod html_md;
pub mod http;
pub mod rfc3339_or_naive;
pub mod strings;
pub mod timer;

use anyhow::Result;

pub trait IntoAnyhowResult<T> {
    fn into_anyhow_result(self) -> Result<T>;
}

impl<T> IntoAnyhowResult<T> for reqwest::Result<T> {
    fn into_anyhow_result(self) -> Result<T> {
        Ok(self?)
    }
}
