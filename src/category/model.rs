//! Category JSON shapes for `--json` output.

use serde::Serialize;

/// One category from `metaWeblog.getCategories` (after filtering system markers).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CategoryInfo {
    pub(crate) title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
}

/// Success body for `category create`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CreateCategoryJson {
    pub(crate) id: i64,
    pub(crate) title: String,
}
