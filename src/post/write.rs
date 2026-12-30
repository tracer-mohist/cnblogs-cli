//! Build write-API create/update payloads from Markdown + flags.

use std::io::Read;
use std::path::Path;

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::post::command::MarkdownWriteFlags;
use crate::post::frontmatter::split_front_matter;
use crate::shared::error::{Error, Result};

/// How publish/draft should be applied for a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PublishDecision {
    /// Explicit draft (`false`) or publish (`true`).
    Set(bool),
    /// Update only: keep the server's current `isDraft`.
    KeepExisting,
}

/// Fields collected from a file and/or flags before category-name lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PostPatch {
    pub(crate) title: Option<String>,
    pub(crate) body: Option<String>,
    pub(crate) category_ids: Vec<u64>,
    pub(crate) category_names: Vec<String>,
    pub(crate) categories_set: bool,
    pub(crate) tags: Vec<String>,
    pub(crate) tags_set: bool,
    /// Post summary (`description` on the write API). Empty string clears it.
    pub(crate) description: Option<String>,
    pub(crate) description_set: bool,
    pub(crate) publish: PublishDecision,
    /// Submit to the homepage candidate area (`inSiteCandidate`).
    pub(crate) in_site_candidate: bool,
    /// Optional site category (`siteCategoryId`). `None` leaves the field unchanged on update.
    pub(crate) site_category_id: Option<i64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct WritePostJson {
    pub(crate) id: u64,
    pub(crate) published: bool,
}

/// Read Markdown from a file path, or from stdin when `path` is `-`.
pub(crate) fn load_markdown_file(path: &Path) -> Result<String> {
    if path.as_os_str() == "-" {
        return load_markdown_reader(std::io::stdin(), "stdin");
    }
    std::fs::read_to_string(path).map_err(|err| {
        Error::Io(format!(
            "failed to read Markdown file {}: {err}",
            path.display()
        ))
    })
}

/// Read Markdown from any [`Read`] (tests pass an in-memory cursor).
pub(crate) fn load_markdown_reader(mut reader: impl Read, label: &str) -> Result<String> {
    let mut buf = String::new();
    reader
        .read_to_string(&mut buf)
        .map_err(|err| Error::Io(format!("failed to read Markdown from {label}: {err}")))?;
    Ok(buf)
}

pub(crate) fn prepare_post_for_create(
    source: &str,
    flags: &MarkdownWriteFlags,
) -> Result<PostPatch> {
    let mut patch = prepare_from_source(source, flags)?;
    if patch
        .title
        .as_ref()
        .is_none_or(|title| title.trim().is_empty())
    {
        return Err(Error::Usage(
            "post title is required (pass --title or set front matter title)".into(),
        ));
    }
    if patch.publish == PublishDecision::KeepExisting {
        patch.publish = PublishDecision::Set(false);
    }
    patch.body = Some(patch.body.unwrap_or_default());
    Ok(patch)
}

pub(crate) fn prepare_post_for_update_file(
    source: &str,
    flags: &MarkdownWriteFlags,
) -> Result<PostPatch> {
    let patch = prepare_from_source(source, flags)?;
    if patch
        .title
        .as_ref()
        .is_none_or(|title| title.trim().is_empty())
    {
        return Err(Error::Usage(
            "post title is required (pass --title or set front matter title)".into(),
        ));
    }
    Ok(patch)
}

pub(crate) fn prepare_metadata_only(flags: &MarkdownWriteFlags) -> Result<PostPatch> {
    let (category_ids, category_names, categories_set) = category_selection(flags, &[]);
    let (tags, tags_set) = if flags.tag.is_empty() {
        (Vec::new(), false)
    } else {
        (flags.tag.clone(), true)
    };
    let (description, description_set) = match &flags.description {
        Some(value) => (Some(value.clone()), true),
        None => (None, false),
    };
    let publish = resolve_publish_decision(flags.draft, flags.publish, None);
    let title = flags.title.clone().filter(|value| !value.trim().is_empty());
    let site_category_id = site_category_id_from_flags(flags)?;
    if title.is_none()
        && !categories_set
        && !tags_set
        && !description_set
        && publish == PublishDecision::KeepExisting
        && !flags.in_site_candidate
        && site_category_id.is_none()
    {
        return Err(Error::Usage(
            "post update requires a Markdown file or at least one of --title, --category, --category-id, --tag, --description, --publish, --draft, --in-site-candidate, --site-category-id".into(),
        ));
    }
    Ok(PostPatch {
        title,
        body: None,
        category_ids,
        category_names,
        categories_set,
        tags,
        tags_set,
        description,
        description_set,
        publish,
        in_site_candidate: flags.in_site_candidate,
        site_category_id,
    })
}

fn prepare_from_source(source: &str, flags: &MarkdownWriteFlags) -> Result<PostPatch> {
    let (fm, body) = split_front_matter(source)?;
    let title = flags
        .title
        .clone()
        .or(fm.title)
        .filter(|value| !value.trim().is_empty());
    let (category_ids, category_names, categories_set) = category_selection(flags, &fm.categories);
    let (tags, tags_set) = if flags.tag.is_empty() {
        if fm.tags.is_empty() {
            (Vec::new(), false)
        } else {
            (fm.tags, true)
        }
    } else {
        (flags.tag.clone(), true)
    };
    let (description, description_set) = if let Some(value) = &flags.description {
        (Some(value.clone()), true)
    } else if let Some(value) = fm.description {
        (Some(value), true)
    } else {
        (None, false)
    };
    Ok(PostPatch {
        title,
        body: Some(body),
        category_ids,
        category_names,
        categories_set,
        tags,
        tags_set,
        description,
        description_set,
        publish: resolve_publish_decision(flags.draft, flags.publish, fm.draft),
        in_site_candidate: flags.in_site_candidate,
        site_category_id: site_category_id_from_flags(flags)?,
    })
}

fn category_selection(
    flags: &MarkdownWriteFlags,
    front_matter: &[String],
) -> (Vec<u64>, Vec<String>, bool) {
    if !flags.category.is_empty() || !flags.category_id.is_empty() {
        return (flags.category_id.clone(), flags.category.clone(), true);
    }
    if front_matter.is_empty() {
        (Vec::new(), Vec::new(), false)
    } else {
        (Vec::new(), front_matter.to_vec(), true)
    }
}

/// Flags / front matter → decision. Unspecified stays [`PublishDecision::KeepExisting`].
pub(crate) fn resolve_publish_decision(
    flag_draft: bool,
    flag_publish: bool,
    fm_draft: Option<bool>,
) -> PublishDecision {
    if flag_publish {
        PublishDecision::Set(true)
    } else if flag_draft {
        PublishDecision::Set(false)
    } else if let Some(draft) = fm_draft {
        PublishDecision::Set(!draft)
    } else {
        PublishDecision::KeepExisting
    }
}

fn site_category_id_from_flags(flags: &MarkdownWriteFlags) -> Result<Option<i64>> {
    match flags.site_category_id {
        Some(id) => {
            let parsed = i64::try_from(id).map_err(|_err| {
                Error::Usage(format!(
                    "site category id {id} does not fit in a JSON number"
                ))
            })?;
            Ok(Some(parsed))
        }
        None => Ok(None),
    }
}

/// Homepage candidate submission is only valid for a published post.
pub(crate) fn require_published_for_candidate(patch: &PostPatch, published: bool) -> Result<()> {
    if patch.in_site_candidate && !published {
        return Err(Error::Usage(
            "homepage candidate submission requires a published post (pass --publish)".into(),
        ));
    }
    Ok(())
}

pub(crate) fn explicit_category_ids(ids: &[u64]) -> Result<Vec<i64>> {
    ids.iter()
        .map(|id| {
            i64::try_from(*id).map_err(|_err| {
                Error::Usage(format!("category id {id} does not fit in a JSON number"))
            })
        })
        .collect()
}

/// Create body (`POST /posts`, `id: -1`). `category_ids` are already resolved.
pub(crate) fn build_create_body(patch: &PostPatch, category_ids: &[i64]) -> Value {
    let publish = match patch.publish {
        PublishDecision::Set(value) => value,
        PublishDecision::KeepExisting => false,
    };
    let mut body = json!({
        "id": -1,
        "author": "",
        "autoDesc": "",
        "blogTeamIds": [],
        "canChangeCreatedTime": false,
        "categoryIds": category_ids,
        "changeCreatedTime": false,
        "changePostType": false,
        "description": if patch.description_set {
            patch.description.clone().unwrap_or_default()
        } else {
            String::new()
        },
        "displayOnHomePage": true,
        "entryName": "",
        "featuredImage": "",
        "inSiteCandidate": patch.in_site_candidate,
        "inSiteHome": false,
        "includeInMainSyndication": false,
        "isAllowComments": true,
        "isDraft": !publish,
        "isMarkdown": true,
        "isOnlyForRegisterUser": false,
        "isPinned": false,
        "isPublished": publish,
        "isUpdateDateAdded": false,
        "postBody": patch.body.clone().unwrap_or_default(),
        "postType": 1,
        "accessPermission": 0,
        "removeScript": true,
        "tags": if patch.tags_set { patch.tags.clone() } else { Vec::<String>::new() },
        "title": patch.title.clone().unwrap_or_default(),
    });
    if let Some(site_category_id) = patch.site_category_id
        && let Some(obj) = body.as_object_mut()
    {
        obj.insert("siteCategoryId".into(), Value::from(site_category_id));
    }
    body
}

/// Dry-run create/update view. Category names are shown without a network lookup.
///
/// For updates, omitted patch fields are listed in `unchanged_fields` (kept from
/// the current resource on a real write) instead of placeholder strings in `body`.
pub(crate) struct DryRunWriteBody {
    pub(crate) body: Value,
    pub(crate) unchanged_fields: Vec<&'static str>,
}

/// Dry-run create/update view. Category names are shown without a network lookup.
pub(crate) fn dry_run_write_body(post_id: i64, patch: &PostPatch) -> Result<DryRunWriteBody> {
    let ids = explicit_category_ids(&patch.category_ids)?;
    let mut preview = if post_id < 0 {
        DryRunWriteBody {
            body: build_create_body(patch, &ids),
            unchanged_fields: Vec::new(),
        }
    } else {
        dry_run_update_skeleton(post_id, patch, &ids)
    };
    if !patch.category_names.is_empty()
        && let Some(obj) = preview.body.as_object_mut()
    {
        obj.insert(
            "categoryNames".into(),
            Value::Array(
                patch
                    .category_names
                    .iter()
                    .cloned()
                    .map(Value::String)
                    .collect(),
            ),
        );
    }
    Ok(preview)
}

fn dry_run_update_skeleton(post_id: i64, patch: &PostPatch, ids: &[i64]) -> DryRunWriteBody {
    let mut map = Map::new();
    let mut unchanged_fields = Vec::new();
    map.insert("id".into(), Value::from(post_id));
    match patch.title.as_deref() {
        Some(text) => {
            map.insert("title".into(), Value::String(text.to_owned()));
        }
        None => unchanged_fields.push("title"),
    }
    match patch.body.as_deref() {
        Some(text) => {
            map.insert("postBody".into(), Value::String(text.to_owned()));
            map.insert("isMarkdown".into(), Value::Bool(true));
        }
        None => unchanged_fields.push("postBody"),
    }
    map.insert("postType".into(), json!(1));
    match patch.publish {
        PublishDecision::Set(publish) => {
            map.insert("isDraft".into(), Value::Bool(!publish));
        }
        PublishDecision::KeepExisting => unchanged_fields.push("isDraft"),
    }
    if patch.categories_set {
        map.insert("categoryIds".into(), json!(ids));
    } else {
        unchanged_fields.push("categoryIds");
    }
    if patch.tags_set {
        map.insert("tags".into(), json!(patch.tags));
    } else {
        unchanged_fields.push("tags");
    }
    if patch.description_set {
        map.insert(
            "description".into(),
            Value::String(patch.description.clone().unwrap_or_default()),
        );
    } else {
        unchanged_fields.push("description");
    }
    if patch.in_site_candidate {
        map.insert("inSiteCandidate".into(), Value::Bool(true));
        map.insert("inSiteHome".into(), Value::Bool(false));
    }
    if let Some(site_category_id) = patch.site_category_id {
        map.insert("siteCategoryId".into(), Value::from(site_category_id));
    }
    DryRunWriteBody {
        body: Value::Object(map),
        unchanged_fields,
    }
}

/// Overlay a patch onto a `blogPost` object returned by `GET /posts/{id}`.
pub(crate) fn apply_patch(
    post: &mut Map<String, Value>,
    post_id: u64,
    patch: &PostPatch,
    category_ids: Option<&[i64]>,
) -> Result<()> {
    let id = i64::try_from(post_id)
        .map_err(|_err| Error::Usage(format!("post id {post_id} does not fit in a JSON number")))?;
    post.insert("id".into(), Value::from(id));
    if let Some(title) = &patch.title {
        post.insert("title".into(), Value::String(title.clone()));
    }
    if let Some(body) = &patch.body {
        post.insert("postBody".into(), Value::String(body.clone()));
        post.insert("isMarkdown".into(), Value::Bool(true));
    }
    if let Some(ids) = category_ids {
        post.insert("categoryIds".into(), json!(ids));
    }
    if patch.tags_set {
        post.insert("tags".into(), json!(patch.tags));
    }
    if patch.description_set {
        post.insert(
            "description".into(),
            Value::String(patch.description.clone().unwrap_or_default()),
        );
    }
    if let PublishDecision::Set(publish) = patch.publish {
        post.insert("isDraft".into(), Value::Bool(!publish));
        post.insert("isPublished".into(), Value::Bool(publish));
    }
    if patch.in_site_candidate {
        post.insert("inSiteCandidate".into(), Value::Bool(true));
        // SPA candidate and homepage flags are mutually exclusive.
        post.insert("inSiteHome".into(), Value::Bool(false));
    }
    if let Some(site_category_id) = patch.site_category_id {
        post.insert("siteCategoryId".into(), Value::from(site_category_id));
    }
    post.insert("postType".into(), json!(1));
    Ok(())
}

pub(crate) fn published_flag(post: &Map<String, Value>) -> bool {
    match post.get("isDraft").and_then(Value::as_bool) {
        Some(is_draft) => !is_draft,
        None => post
            .get("isPublished")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

pub(crate) fn parse_saved_post_id(text: &str) -> Result<u64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(Error::Decode("write API post response was empty".into()));
    }
    let value: Value = serde_json::from_str(trimmed)?;
    let id = json_i64(value.get("id"))
        .ok_or_else(|| Error::Decode("write API post response missing id".into()))?;
    u64::try_from(id).map_err(|_err| Error::Decode(format!("post id {id} is out of range")))
}

pub(crate) fn json_i64(node: Option<&Value>) -> Option<i64> {
    let value = node?;
    if value.is_null() {
        return None;
    }
    if let Some(number) = value.as_i64() {
        return Some(number);
    }
    value.as_u64().and_then(|number| i64::try_from(number).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(
        title: Option<&str>,
        category: &[&str],
        category_id: &[u64],
        tag: &[&str],
        draft: bool,
        publish: bool,
    ) -> MarkdownWriteFlags {
        flags_with_description(title, category, category_id, tag, None, draft, publish)
    }

    fn flags_with_description(
        title: Option<&str>,
        category: &[&str],
        category_id: &[u64],
        tag: &[&str],
        description: Option<&str>,
        draft: bool,
        publish: bool,
    ) -> MarkdownWriteFlags {
        MarkdownWriteFlags {
            title: title.map(str::to_owned),
            category: category.iter().map(|s| (*s).to_owned()).collect(),
            category_id: category_id.to_vec(),
            tag: tag.iter().map(|s| (*s).to_owned()).collect(),
            description: description.map(str::to_owned),
            draft,
            publish,
            in_site_candidate: false,
            site_category_id: None,
            dry_run: false,
        }
    }

    #[test]
    fn flag_title_overrides_front_matter() {
        let source = "---\ntitle: fm\ncategories: [c1]\ntags: [t1]\ndraft: true\n---\nbody\n";
        let patch = prepare_post_for_create(
            source,
            &flags(Some("cli"), &["c2"], &[9], &["t2"], false, true),
        )
        .unwrap();
        assert_eq!(patch.title.as_deref(), Some("cli"));
        assert_eq!(patch.category_names, vec!["c2"]);
        assert_eq!(patch.category_ids, vec![9]);
        assert_eq!(patch.tags, vec!["t2"]);
        assert_eq!(patch.publish, PublishDecision::Set(true));
        assert!(patch.categories_set);
    }

    #[test]
    fn create_unspecified_defaults_to_draft() {
        let patch = prepare_post_for_create(
            "---\ntitle: T\n---\nbody\n",
            &flags(None, &[], &[], &[], false, false),
        )
        .unwrap();
        assert_eq!(patch.publish, PublishDecision::Set(false));
        let body = build_create_body(&patch, &[]);
        assert_eq!(body["id"], -1);
        assert_eq!(body["isDraft"], true);
        assert_eq!(body["isMarkdown"], true);
        assert_eq!(body["postType"], 1);
        assert_eq!(body["postBody"], "body\n");
        assert_eq!(body["inSiteCandidate"], false);
        assert!(body.get("siteCategoryId").is_none());
    }

    #[test]
    fn create_in_site_candidate_sets_write_fields() {
        let mut write_flags = flags(Some("T"), &[], &[], &[], false, true);
        write_flags.in_site_candidate = true;
        write_flags.site_category_id = Some(12);
        let patch = prepare_post_for_create("---\ntitle: T\n---\nbody\n", &write_flags).unwrap();
        require_published_for_candidate(&patch, true).unwrap();
        let body = build_create_body(&patch, &[]);
        assert_eq!(body["inSiteCandidate"], true);
        assert_eq!(body["inSiteHome"], false);
        assert_eq!(body["siteCategoryId"], 12);
        assert_eq!(body["isDraft"], false);
    }

    #[test]
    fn candidate_on_draft_is_usage() {
        let mut write_flags = flags(Some("T"), &[], &[], &[], true, false);
        write_flags.in_site_candidate = true;
        let patch = prepare_post_for_create("---\ntitle: T\n---\nbody\n", &write_flags).unwrap();
        let err = require_published_for_candidate(&patch, false).unwrap_err();
        assert!(matches!(err, Error::Usage(_)));
    }

    #[test]
    fn update_candidate_dry_run_shows_write_fields() {
        let mut write_flags = flags(None, &[], &[], &[], false, false);
        write_flags.in_site_candidate = true;
        write_flags.site_category_id = Some(7);
        let patch = prepare_metadata_only(&write_flags).unwrap();
        let preview = dry_run_write_body(42, &patch).unwrap();
        assert_eq!(preview.body["inSiteCandidate"], true);
        assert_eq!(preview.body["inSiteHome"], false);
        assert_eq!(preview.body["siteCategoryId"], 7);
        assert!(preview.unchanged_fields.contains(&"title"));
        assert!(!preview.unchanged_fields.contains(&"inSiteCandidate"));
    }

    #[test]
    fn omitted_candidate_stays_unchanged_on_update() {
        let patch =
            prepare_metadata_only(&flags(Some("Only title"), &[], &[], &[], false, false)).unwrap();
        assert!(!patch.in_site_candidate);
        assert!(patch.site_category_id.is_none());
        let mut post = serde_json::json!({
            "id": 3,
            "title": "Old",
            "inSiteCandidate": true,
            "inSiteHome": false,
            "siteCategoryId": 9,
            "postBody": "body"
        });
        apply_patch(post.as_object_mut().unwrap(), 3, &patch, None).unwrap();
        assert_eq!(post["inSiteCandidate"], true);
        assert_eq!(post["siteCategoryId"], 9);
        assert_eq!(post["title"], "Only title");
    }

    #[test]
    fn update_unspecified_keeps_existing_on_dry_run() {
        let patch = prepare_post_for_update_file(
            "---\ntitle: T\n---\nbody\n",
            &flags(None, &[], &[], &[], false, false),
        )
        .unwrap();
        assert_eq!(patch.publish, PublishDecision::KeepExisting);
        let preview = dry_run_write_body(4, &patch).unwrap();
        assert_eq!(preview.body["title"], "T");
        assert_eq!(preview.body["postBody"], "body\n");
        assert_eq!(preview.body["isMarkdown"], true);
        assert!(preview.body.get("isDraft").is_none());
        assert!(preview.body.get("categoryIds").is_none());
        assert!(preview.body.get("tags").is_none());
        assert_eq!(
            preview.unchanged_fields,
            vec!["isDraft", "categoryIds", "tags", "description"]
        );
        assert!(
            !serde_json::to_string(&preview.body)
                .unwrap()
                .contains(":\"unchanged\"")
        );
    }

    #[test]
    fn create_and_update_send_description() {
        let patch = prepare_post_for_create(
            "---\ntitle: T\ndescription: from-fm\n---\nbody\n",
            &flags_with_description(None, &[], &[], &[], Some("from-flag"), false, false),
        )
        .unwrap();
        assert!(patch.description_set);
        assert_eq!(patch.description.as_deref(), Some("from-flag"));
        let created = build_create_body(&patch, &[]);
        assert_eq!(created["description"], "from-flag");

        let update = prepare_metadata_only(&flags_with_description(
            None,
            &[],
            &[],
            &[],
            Some("new summary"),
            false,
            false,
        ))
        .unwrap();
        let preview = dry_run_write_body(9, &update).unwrap();
        assert_eq!(preview.body["description"], "new summary");
        assert!(!preview.unchanged_fields.contains(&"description"));

        let mut post = serde_json::json!({
            "id": 1,
            "title": "Old",
            "postBody": "keep-me",
            "description": "old summary",
            "isDraft": true
        });
        apply_patch(post.as_object_mut().unwrap(), 1, &update, None).unwrap();
        assert_eq!(post["description"], "new summary");
        assert_eq!(post["postBody"], "keep-me");
    }

    #[test]
    fn omitted_description_stays_unchanged_on_update() {
        let patch =
            prepare_metadata_only(&flags(Some("Only title"), &[], &[], &[], false, false)).unwrap();
        assert!(!patch.description_set);
        let preview = dry_run_write_body(3, &patch).unwrap();
        assert!(preview.body.get("description").is_none());
        assert!(preview.unchanged_fields.contains(&"description"));

        let mut post = serde_json::json!({
            "id": 3,
            "title": "Old",
            "description": "keep summary",
            "postBody": "body"
        });
        apply_patch(post.as_object_mut().unwrap(), 3, &patch, None).unwrap();
        assert_eq!(post["description"], "keep summary");
        assert_eq!(post["title"], "Only title");
    }

    #[test]
    fn dry_run_shows_category_names_without_ids() {
        let patch = prepare_post_for_create(
            "---\ntitle: T\ncategories: [Rust]\n---\nbody\n",
            &flags(None, &[], &[], &[], false, false),
        )
        .unwrap();
        let preview = dry_run_write_body(-1, &patch).unwrap();
        assert_eq!(preview.unchanged_fields, Vec::<&str>::new());
        assert_eq!(preview.body["categoryIds"], json!([]));
        assert_eq!(preview.body["categoryNames"], json!(["Rust"]));
    }

    #[test]
    fn metadata_only_requires_a_change() {
        let err = prepare_metadata_only(&flags(None, &[], &[], &[], false, false)).unwrap_err();
        assert!(matches!(err, Error::Usage(_)));
    }

    #[test]
    fn apply_patch_preserves_omitted_body() {
        let mut post = serde_json::json!({
            "id": 1,
            "title": "Old",
            "postBody": "keep-me",
            "isDraft": true,
            "categoryIds": [3],
            "tags": ["old"]
        });
        let obj = post.as_object_mut().unwrap();
        let patch =
            prepare_metadata_only(&flags(Some("New"), &[], &[], &[], false, false)).unwrap();
        apply_patch(obj, 7, &patch, None).unwrap();
        assert_eq!(post["id"], 7);
        assert_eq!(post["title"], "New");
        assert_eq!(post["postBody"], "keep-me");
        assert_eq!(post["isDraft"], true);
        assert_eq!(post["categoryIds"], json!([3]));
    }

    #[test]
    fn missing_title_is_usage() {
        let err = prepare_post_for_create("no title\n", &flags(None, &[], &[], &[], false, false))
            .unwrap_err();
        assert!(matches!(err, Error::Usage(_)));
    }

    #[test]
    fn load_markdown_reader_from_memory() {
        let src = "---\ntitle: from-stdin\n---\n\nbody\n";
        let loaded = load_markdown_reader(src.as_bytes(), "stdin").unwrap();
        assert_eq!(loaded, src);
        let patch =
            prepare_post_for_create(&loaded, &flags(None, &[], &[], &[], false, false)).unwrap();
        assert_eq!(patch.title.as_deref(), Some("from-stdin"));
        assert!(patch.body.as_deref().unwrap_or("").contains("body"));
    }
}
