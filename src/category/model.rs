//! Category JSON shapes for `--json` output and the write API.

use serde::Serialize;
use serde_json::{Map, Value};

use crate::shared::error::{Error, Result};

/// One blog category from `GET /v2/blog-category-types/1/categories`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Category {
    pub(crate) category_id: i64,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) item_count: i64,
    pub(crate) visible: bool,
    pub(crate) order: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) parent_id: Option<i64>,
}

/// Wire body for `PUT /category/blog/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CategoryUpdateBody {
    pub(crate) category_id: i64,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) item_count: i64,
    pub(crate) order: i64,
    pub(crate) visible: bool,
}

impl Category {
    pub(crate) fn to_update_body(&self) -> CategoryUpdateBody {
        CategoryUpdateBody {
            category_id: self.category_id,
            title: self.title.clone(),
            description: self.description.clone(),
            item_count: self.item_count,
            order: self.order,
            visible: self.visible,
        }
    }
}

/// Create payload (`POST /category/blog/1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CategoryCreateBody {
    pub(crate) title: String,
    pub(crate) visible: bool,
    pub(crate) description: String,
}

/// Success body for `category create`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CreateCategoryJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) category_id: Option<i64>,
    pub(crate) title: String,
    pub(crate) visible: bool,
    pub(crate) description: String,
}

/// One site preset category (`GET /category/site`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SiteCategory {
    pub(crate) id: i64,
    pub(crate) title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) parent_id: Option<i64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) children: Vec<Self>,
}

pub(crate) fn parse_category_list(text: &str) -> Result<Vec<Category>> {
    let value: Value = serde_json::from_str(text.trim())?;
    let items = category_array(&value)?;
    items.iter().map(parse_category).collect()
}

pub(crate) fn parse_site_categories(text: &str) -> Result<Vec<SiteCategory>> {
    let value: Value = serde_json::from_str(text.trim())?;
    let items = value
        .as_array()
        .ok_or_else(|| Error::Decode("site category list was not an array".into()))?;
    items.iter().map(parse_site_category).collect()
}

pub(crate) fn optional_created_id(text: &str) -> Option<i64> {
    let value: Value = serde_json::from_str(text.trim()).ok()?;
    json_i64(value.get("categoryId"))
        .or_else(|| json_i64(value.get("category_id")))
        .or_else(|| json_i64(value.get("id")))
}

fn category_array(value: &Value) -> Result<&Vec<Value>> {
    if let Some(items) = value.as_array() {
        return Ok(items);
    }
    value
        .get("categories")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Decode("category list missing categories array".into()))
}

fn parse_category(value: &Value) -> Result<Category> {
    let obj = value
        .as_object()
        .ok_or_else(|| Error::Decode("category entry was not an object".into()))?;
    let category_id = json_i64(obj.get("categoryId"))
        .or_else(|| json_i64(obj.get("category_id")))
        .or_else(|| json_i64(obj.get("id")))
        .ok_or_else(|| Error::Decode("category missing categoryId".into()))?;
    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let description = obj
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let item_count = json_i64(obj.get("itemCount"))
        .or_else(|| json_i64(obj.get("count")))
        .unwrap_or(0);
    let visible = obj.get("visible").and_then(Value::as_bool).unwrap_or(true);
    let order = json_i64(obj.get("order")).unwrap_or(0);
    let parent_id = json_i64(obj.get("parentId")).or_else(|| json_i64(obj.get("parent_id")));
    Ok(Category {
        category_id,
        title,
        description,
        item_count,
        visible,
        order,
        parent_id,
    })
}

fn parse_site_category(value: &Value) -> Result<SiteCategory> {
    let obj = value
        .as_object()
        .ok_or_else(|| Error::Decode("site category was not an object".into()))?;
    let id =
        json_i64(obj.get("id")).ok_or_else(|| Error::Decode("site category missing id".into()))?;
    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let parent_id = json_i64(obj.get("parentId")).or_else(|| json_i64(obj.get("parent_id")));
    let children = match obj.get("children").and_then(Value::as_array) {
        Some(items) => items
            .iter()
            .map(parse_site_category)
            .collect::<Result<_>>()?,
        None => Vec::new(),
    };
    Ok(SiteCategory {
        id,
        title,
        parent_id,
        children,
    })
}

pub(crate) fn json_i64(node: Option<&Value>) -> Option<i64> {
    let value = node?;
    if value.is_null() {
        return None;
    }
    if let Some(n) = value.as_i64() {
        return Some(n);
    }
    if let Some(n) = value.as_u64() {
        return i64::try_from(n).ok();
    }
    value.as_str().and_then(|text| text.parse().ok())
}

/// Dry-run update view without fetching the current category.
///
/// `body` holds only fields supplied on the CLI (plus `categoryId`). Names in
/// `unchanged_fields` keep their current server values on a real write.
pub(crate) struct DryRunUpdateBody {
    pub(crate) body: Value,
    pub(crate) unchanged_fields: Vec<&'static str>,
}

/// Fields a dry-run update can show without fetching the current category.
pub(crate) fn dry_run_update_body(
    id: i64,
    title: Option<&str>,
    description: Option<&str>,
    visible: Option<bool>,
    order: Option<i64>,
) -> DryRunUpdateBody {
    let mut map = Map::new();
    let mut unchanged_fields = Vec::new();
    map.insert("categoryId".into(), Value::from(id));
    match title {
        Some(text) => {
            map.insert("title".into(), Value::String(text.to_owned()));
        }
        None => unchanged_fields.push("title"),
    }
    match description {
        Some(text) => {
            map.insert("description".into(), Value::String(text.to_owned()));
        }
        None => unchanged_fields.push("description"),
    }
    match visible {
        Some(flag) => {
            map.insert("visible".into(), Value::Bool(flag));
        }
        None => unchanged_fields.push("visible"),
    }
    match order {
        Some(value) => {
            map.insert("order".into(), Value::from(value));
        }
        None => unchanged_fields.push("order"),
    }
    // Real writes send the current itemCount; dry-run never fetches it.
    unchanged_fields.push("itemCount");
    DryRunUpdateBody {
        body: Value::Object(map),
        unchanged_fields,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_run_update_lists_omitted_fields_without_placeholders() {
        let preview = dry_run_update_body(9, Some(".NET Core"), None, None, None);
        assert_eq!(preview.body["categoryId"], 9);
        assert_eq!(preview.body["title"], ".NET Core");
        assert!(preview.body.get("description").is_none());
        assert!(preview.body.get("visible").is_none());
        assert!(preview.body.get("order").is_none());
        assert!(preview.body.get("itemCount").is_none());
        assert_eq!(
            preview.unchanged_fields,
            vec!["description", "visible", "order", "itemCount"]
        );
        assert!(
            !serde_json::to_string(&preview.body)
                .unwrap()
                .contains(":\"unchanged\"")
        );
    }

    #[test]
    fn parses_wrapped_categories_with_count_alias() {
        let raw = r#"{"categories":[{"categoryId":3,"title":"Rust","description":"rs","count":4,"visible":true,"order":2,"parentId":null}]}"#;
        let list = parse_category_list(raw).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].category_id, 3);
        assert_eq!(list[0].item_count, 4);
        assert_eq!(list[0].title, "Rust");
        assert!(list[0].parent_id.is_none());
    }

    #[test]
    fn parses_site_tree() {
        let raw = r#"[{"id":1,"title":"Dev","parentId":0,"children":[{"id":2,"title":"Rust","parentId":1}]}]"#;
        let list = parse_site_categories(raw).unwrap();
        assert_eq!(list[0].id, 1);
        assert_eq!(list[0].children[0].title, "Rust");
    }
}
