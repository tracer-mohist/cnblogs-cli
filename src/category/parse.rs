//! Parse / filter `MetaWeblog` category payloads.

use crate::shared::error::{Error, Result};
use crate::shared::metaweblog::RpcValue;

use super::model::CategoryInfo;

/// Cnblogs `MetaWeblog` system markers (not user-defined categories).
/// Hidden from `category list` so agents do not treat them as assignable labels.
pub(crate) const PSEUDO_CATEGORY_TITLES: &[&str] = &["[Markdown]", "[发布至博客园首页]"];

pub(crate) fn is_pseudo_category(title: &str) -> bool {
    PSEUDO_CATEGORY_TITLES
        .iter()
        .any(|pseudo| title.eq_ignore_ascii_case(pseudo))
}

pub(crate) fn get_categories_params(username: &str, password: &str) -> Vec<RpcValue> {
    vec![
        RpcValue::String(String::new()),
        RpcValue::String(username.to_owned()),
        RpcValue::String(password.to_owned()),
    ]
}

pub(crate) fn new_category_params(username: &str, password: &str, name: &str) -> Vec<RpcValue> {
    let category = RpcValue::Struct(vec![
        ("name".into(), RpcValue::String(name.to_owned())),
        ("parent_id".into(), RpcValue::Int(0)),
    ]);
    vec![
        RpcValue::String(String::new()),
        RpcValue::String(username.to_owned()),
        RpcValue::String(password.to_owned()),
        category,
    ]
}

pub(crate) fn dry_run_body_for_create(
    username: &str,
    password: &str,
    name: &str,
) -> serde_json::Value {
    serde_json::json!({
        "blog_id": "",
        "username": username,
        "password": password,
        "category": {
            "name": name,
            "parent_id": 0,
        },
    })
}

/// Parse `metaWeblog.getCategories` array; drop system pseudo-categories.
pub(crate) fn parse_categories(value: &RpcValue) -> Result<Vec<CategoryInfo>> {
    let RpcValue::Array(items) = value else {
        return Err(Error::Decode(
            "metaWeblog.getCategories expected array".into(),
        ));
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let info = parse_category_struct(item)?;
        if is_pseudo_category(&info.title) {
            continue;
        }
        out.push(info);
    }
    Ok(out)
}

fn parse_category_struct(value: &RpcValue) -> Result<CategoryInfo> {
    let RpcValue::Struct(members) = value else {
        return Err(Error::Decode(
            "metaWeblog.getCategories item expected struct".into(),
        ));
    };

    let mut title: Option<String> = None;
    let mut id: Option<i64> = None;
    let mut description: Option<String> = None;

    for (name, member) in members {
        match name.as_str() {
            "title" => {
                title = member.as_str().map(str::to_owned);
            }
            "description" => {
                if let Some(s) = member.as_str()
                    && !s.is_empty()
                {
                    description = Some(s.to_owned());
                }
            }
            "categoryid" | "categoryId" | "category_id" => {
                id = parse_id_value(member);
            }
            _ => {}
        }
    }

    let resolved_title = title
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| Error::Decode("metaWeblog.getCategories item missing title".into()))?;

    Ok(CategoryInfo {
        title: resolved_title,
        id,
        description,
    })
}

fn parse_id_value(value: &RpcValue) -> Option<i64> {
    if let Some(n) = value.as_int() {
        return Some(i64::from(n));
    }
    value.as_str()?.trim().parse::<i64>().ok()
}

/// `wp.newCategory` returns an integer (sometimes as string).
pub(crate) fn parse_new_category_id(value: &RpcValue) -> Result<i64> {
    if let Some(n) = value.as_int() {
        return Ok(i64::from(n));
    }
    if let Some(s) = value.as_str() {
        return s
            .trim()
            .parse::<i64>()
            .map_err(|err| Error::Decode(format!("wp.newCategory id '{s}': {err}")));
    }
    Err(Error::Decode(
        "wp.newCategory expected integer or string id".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_markdown_and_homepage_pseudo() {
        let value = RpcValue::Array(vec![
            RpcValue::Struct(vec![
                ("title".into(), RpcValue::String("[Markdown]".into())),
                ("categoryid".into(), RpcValue::String("-5".into())),
                ("description".into(), RpcValue::String("[Markdown]".into())),
            ]),
            RpcValue::Struct(vec![
                (
                    "title".into(),
                    RpcValue::String("[发布至博客园首页]".into()),
                ),
                ("categoryid".into(), RpcValue::String("0".into())),
            ]),
            RpcValue::Struct(vec![
                ("title".into(), RpcValue::String("[随笔分类]Rust".into())),
                ("categoryid".into(), RpcValue::String("42".into())),
                ("description".into(), RpcValue::String("Rust notes".into())),
            ]),
        ]);
        let list = parse_categories(&value).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "[随笔分类]Rust");
        assert_eq!(list[0].id, Some(42));
        assert_eq!(list[0].description.as_deref(), Some("Rust notes"));
    }

    #[test]
    fn parse_new_category_id_int_and_string() {
        assert_eq!(parse_new_category_id(&RpcValue::Int(99)).unwrap(), 99);
        assert_eq!(
            parse_new_category_id(&RpcValue::String("1536823".into())).unwrap(),
            1_536_823
        );
    }
}
