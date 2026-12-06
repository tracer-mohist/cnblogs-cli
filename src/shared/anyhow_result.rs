use anyhow::Result;

pub(crate) trait IntoAnyhowResult<T> {
    fn into_anyhow_result(self) -> Result<T>;
}

impl<T> IntoAnyhowResult<T> for reqwest::Result<T> {
    fn into_anyhow_result(self) -> Result<T> {
        Ok(self?)
    }
}
