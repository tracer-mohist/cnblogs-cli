//! Tag JSON from `GET /tags/list`.

use serde::Serialize;
use serde_json::Value;

use crate::shared::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Tag {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) use_count: i64,
    pub(crate) private_use_count: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) create_time: Option<String>,
    pub(crate) is_preset: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) order: Option<i64>,
}

pub(crate) fn parse_tag_list(text: &str) -> Result<Vec<Tag>> {
    let value: Value = serde_json::from_str(text.trim())?;
    let items = value
        .as_array()
        .ok_or_else(|| Error::Decode("tag list was not an array".into()))?;
    items.iter().map(parse_tag).collect()
}

fn parse_tag(value: &Value) -> Result<Tag> {
    let obj = value
        .as_object()
        .ok_or_else(|| Error::Decode("tag entry was not an object".into()))?;
    let id = json_i64(obj.get("id")).ok_or_else(|| Error::Decode("tag missing id".into()))?;
    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    Ok(Tag {
        id,
        name,
        use_count: json_i64(obj.get("useCount")).unwrap_or(0),
        private_use_count: json_i64(obj.get("privateUseCount")).unwrap_or(0),
        create_time: obj
            .get("createTime")
            .and_then(Value::as_str)
            .map(str::to_owned),
        is_preset: obj
            .get("isPreset")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        order: json_i64(obj.get("order")),
    })
}

fn json_i64(node: Option<&Value>) -> Option<i64> {
    let value = node?;
    if value.is_null() {
        return None;
    }
    if let Some(n) = value.as_i64() {
        return Some(n);
    }
    value.as_u64().and_then(|n| i64::try_from(n).ok())
}
