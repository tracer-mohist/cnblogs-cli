//! Category JSON shapes for `--json` output and the write API.

use serde::Serialize;
use serde_json::{Map, Value};

use crate::shared::error::{Error, Result};

/// One blog category from `GET /v2/blog-category-types/1/categories`.
///
/// `parent_id` is always present in `--json` output: a parent category id, or
/// `null` for a top-level category (including API `parentId` of `0` or null).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Category {
    pub(crate) category_id: i64,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) item_count: i64,
    pub(crate) visible: bool,
    pub(crate) order: i64,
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
    let mut out = Vec::new();
    for item in items {
        append_category_tree(item, None, &mut out)?;
    }
    Ok(out)
}

/// Flatten a category node and its nested `children` into a list with
/// `parent_id` set from the wire field or from nesting under a parent.
fn append_category_tree(
    value: &Value,
    inherited_parent: Option<i64>,
    out: &mut Vec<Category>,
) -> Result<()> {
    let mut cat = parse_category(value)?;
    cat.parent_id = normalize_parent_id(cat.parent_id.or(inherited_parent));
    let category_id = cat.category_id;
    out.push(cat);
    let children = value
        .as_object()
        .and_then(|obj| obj.get("children"))
        .and_then(Value::as_array);
    if let Some(items) = children {
        for child in items {
            append_category_tree(child, Some(category_id), out)?;
        }
    }
    Ok(())
}

/// Top-level parents are JSON `null` (API may send `null` or `0`).
pub(crate) fn normalize_parent_id(raw: Option<i64>) -> Option<i64> {
    match raw {
        Some(0) | None => None,
        Some(id) => Some(id),
    }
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
    let parent_id = normalize_parent_id(
        json_i64(obj.get("parentId")).or_else(|| json_i64(obj.get("parent_id"))),
    );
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

/// Preview used by `category delete` (dry-run and pre-delete guard).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeletePreview {
    pub(crate) category: Category,
    pub(crate) post_ids: Vec<u64>,
}

impl DeletePreview {
    pub(crate) fn dry_run_body(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".into(), Value::from(self.category.category_id));
        map.insert("title".into(), Value::from(self.category.title.as_str()));
        map.insert("item_count".into(), Value::from(self.category.item_count));
        map.insert(
            "post_ids".into(),
            Value::Array(
                self.post_ids
                    .iter()
                    .map(|id| Value::from(*id))
                    .collect::<Vec<_>>(),
            ),
        );
        map.insert(
            "non_empty".into(),
            Value::from(self.category.item_count > 0),
        );
        map.insert(
            "requires_force".into(),
            Value::from(self.category.item_count > 0),
        );
        Value::Object(map)
    }
}

/// Extract post ids from a write-API `GET /posts/list` page body.
pub(crate) fn parse_post_ids_page(text: &str) -> Result<(Vec<u64>, u64)> {
    let value: Value = serde_json::from_str(text.trim())?;
    if let Some(list) = value.as_array() {
        let ids = list.iter().filter_map(json_post_id).collect::<Vec<_>>();
        let total = u64::try_from(ids.len()).unwrap_or(0);
        return Ok((ids, total));
    }
    let obj = value
        .as_object()
        .ok_or_else(|| Error::Decode("post list was not an object".into()))?;
    let list = obj
        .get("postList")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Decode("post list missing postList".into()))?;
    let ids = list.iter().filter_map(json_post_id).collect::<Vec<_>>();
    let total = json_i64(obj.get("postsCount"))
        .and_then(|n| u64::try_from(n).ok())
        .unwrap_or_else(|| u64::try_from(ids.len()).unwrap_or(0));
    Ok((ids, total))
}

fn json_post_id(value: &Value) -> Option<u64> {
    let id = json_i64(value.get("id"))?;
    u64::try_from(id).ok()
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
        let json = serde_json::to_value(&list[0]).unwrap();
        assert!(json.get("parent_id").is_some());
        assert!(json["parent_id"].is_null());
    }

    #[test]
    fn flattens_nested_children_and_keeps_parent_ids() {
        let raw = r#"{
            "categories":[
                {
                    "categoryId":1,"title":"Dev","description":"","count":0,"visible":true,"order":1,"parentId":0,
                    "children":[
                        {"categoryId":2,"title":"Rust","description":"rs","count":1,"visible":true,"order":1,"parentId":1}
                    ]
                },
                {"categoryId":3,"title":"Ops","description":"","count":0,"visible":true,"order":2,"parentId":null}
            ]
        }"#;
        let list = parse_category_list(raw).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].category_id, 1);
        assert_eq!(list[0].parent_id, None);
        assert_eq!(list[1].category_id, 2);
        assert_eq!(list[1].parent_id, Some(1));
        assert_eq!(list[2].category_id, 3);
        assert_eq!(list[2].parent_id, None);
        let child_json = serde_json::to_value(&list[1]).unwrap();
        assert_eq!(child_json["parent_id"], 1);
    }

    #[test]
    fn infers_parent_from_nesting_when_child_omits_parent_id() {
        let raw = r#"{"categories":[{"categoryId":10,"title":"Root","description":"","visible":true,"order":0,"children":[{"categoryId":11,"title":"Child","description":"","visible":true,"order":0}]}]}"#;
        let list = parse_category_list(raw).unwrap();
        assert_eq!(list[1].category_id, 11);
        assert_eq!(list[1].parent_id, Some(10));
    }

    #[test]
    fn parses_site_tree() {
        let raw = r#"[{"id":1,"title":"Dev","parentId":0,"children":[{"id":2,"title":"Rust","parentId":1}]}]"#;
        let list = parse_site_categories(raw).unwrap();
        assert_eq!(list[0].id, 1);
        assert_eq!(list[0].children[0].title, "Rust");
    }

    #[test]
    fn delete_preview_body_lists_item_count_and_post_ids() {
        let preview = DeletePreview {
            category: Category {
                category_id: 2_275_090,
                title: ".NET Core".into(),
                description: String::new(),
                item_count: 2,
                visible: true,
                order: 1,
                parent_id: None,
            },
            post_ids: vec![11, 22],
        };
        let body = preview.dry_run_body();
        assert_eq!(body["id"], 2_275_090);
        assert_eq!(body["item_count"], 2);
        assert_eq!(body["post_ids"][0], 11);
        assert_eq!(body["post_ids"][1], 22);
        assert_eq!(body["non_empty"], true);
        assert_eq!(body["requires_force"], true);
    }

    #[test]
    fn parses_post_ids_from_wrapped_list() {
        let raw = r#"{"pageIndex":1,"pageSize":10,"postsCount":2,"postList":[{"id":11,"title":"a"},{"id":22,"title":"b"}]}"#;
        let (ids, total) = parse_post_ids_page(raw).unwrap();
        assert_eq!(ids, vec![11, 22]);
        assert_eq!(total, 2);
    }
}
