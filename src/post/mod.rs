pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod frontmatter;
pub(crate) mod model;
pub(crate) mod write;

use owo_colors::OwoColorize;
use serde_json::{Map, Value, json};

use crate::shared::config::{require_blog_app, require_openapi_token};
use crate::shared::context::Context;
use crate::shared::error::{Error, Result};
use crate::shared::json_out::DeletedBody;
use crate::shared::urls;
use crate::shared::write_guard::{emit_dry_run, emit_dry_run_with_unchanged, require_yes};

use self::command::{
    CommentAction, CommentCommand, CommentCreateArgs, CommentListArgs, CreateArgs, DeleteArgs,
    ListArgs, PostAction, PostCommand, ReplayArgs, ShowArgs, UpdateArgs,
};
use self::model::{
    CommentCreatedFlag, CommentCreatedId, MyConfigJson, PostFullJson, PostShowJson, WritePostPage,
    WritePostSummary,
};
use self::write::{
    PostPatch, PublishDecision, WritePostJson, apply_patch, build_create_body, dry_run_write_body,
    explicit_category_ids, json_i64, load_markdown_file, parse_saved_post_id,
    prepare_metadata_only, prepare_post_for_create, prepare_post_for_update_file, published_flag,
    require_published_for_candidate,
};

pub(crate) async fn endpoint(cmd: PostCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        PostAction::Create(arg) => handle_create(arg, ctx).await,
        PostAction::Update(arg) => handle_update(arg, ctx).await,
        PostAction::Delete(arg) => handle_delete(arg, ctx).await,
        PostAction::List(arg) => handle_list(arg, ctx).await,
        PostAction::Comment(comment) => handle_comment(comment, ctx).await,
        PostAction::Replay(arg) => handle_replay(arg, ctx).await,
        PostAction::Show(arg) => handle_show(arg, ctx).await,
    }
}

async fn handle_create(arg: CreateArgs, ctx: &mut Context) -> Result<()> {
    let source = load_markdown_file(&arg.file)?;
    let patch = prepare_post_for_create(&source, &arg.flags)?;
    let create_published = matches!(patch.publish, PublishDecision::Set(true));
    require_published_for_candidate(&patch, create_published)?;
    let target = urls::write_url("posts");
    if arg.flags.dry_run {
        let preview = dry_run_write_body(-1, &patch)?;
        return emit_dry_run_with_unchanged(
            &mut ctx.terminal,
            ctx.json,
            "POST",
            &target,
            preview.body,
            preview.unchanged_fields.as_slice(),
            &[],
        );
    }
    require_openapi_token(&ctx.cache)?;
    let category_ids = resolve_category_ids(ctx, &patch).await?;
    let payload = build_create_body(&patch, &category_ids);
    let text = api::write_post_json(&ctx.client, &payload).await?;
    let id = parse_saved_post_id(&text)?;
    let published = payload
        .get("isDraft")
        .and_then(Value::as_bool)
        .is_some_and(|is_draft| !is_draft);
    if patch.in_site_candidate {
        verify_candidate_submission(ctx, id).await?;
    }
    write_post_success(ctx, id, published)
}

async fn handle_update(arg: UpdateArgs, ctx: &mut Context) -> Result<()> {
    let patch = match &arg.file {
        Some(path) => {
            let source = load_markdown_file(path)?;
            prepare_post_for_update_file(&source, &arg.flags)?
        }
        None => prepare_metadata_only(&arg.flags)?,
    };
    let target = urls::write_url("posts");
    if arg.flags.dry_run {
        let id = i64::try_from(arg.id).map_err(|_err| {
            Error::Usage(format!("post id {} does not fit in a JSON number", arg.id))
        })?;
        let preview = dry_run_write_body(id, &patch)?;
        return emit_dry_run_with_unchanged(
            &mut ctx.terminal,
            ctx.json,
            "POST",
            &target,
            preview.body,
            preview.unchanged_fields.as_slice(),
            &[],
        );
    }
    require_openapi_token(&ctx.cache)?;
    let current_text = api::write_get_text(&ctx.client, &format!("posts/{}", arg.id)).await?;
    let mut blog_post = blog_post_object(&current_text, arg.id)?;
    let category_ids = if patch.categories_set {
        Some(resolve_category_ids(ctx, &patch).await?)
    } else {
        None
    };
    apply_patch(&mut blog_post, arg.id, &patch, category_ids.as_deref())?;
    let published_after_patch = published_flag(&blog_post);
    require_published_for_candidate(&patch, published_after_patch)?;
    if patch.in_site_candidate {
        refuse_if_candidate_not_allowed(
            &current_text,
            arg.id,
            published_flag_before_patch(&current_text, arg.id)?,
        )?;
    }
    let payload = Value::Object(blog_post);
    let text = api::write_post_json(&ctx.client, &payload).await?;
    let id = parse_saved_post_id(&text)?;
    let published = payload.as_object().is_some_and(published_flag);
    if patch.in_site_candidate {
        verify_candidate_submission(ctx, id).await?;
    }
    write_post_success(ctx, id, published)
}

fn published_flag_before_patch(text: &str, id: u64) -> Result<bool> {
    let blog_post = blog_post_object(text, id)?;
    Ok(published_flag(&blog_post))
}

/// Refuse candidate submission when the current published post cannot be submitted.
/// Drafts that this write will publish skip the pre-check; verification after `POST` still runs.
fn refuse_if_candidate_not_allowed(text: &str, id: u64, currently_published: bool) -> Result<()> {
    if !currently_published {
        return Ok(());
    }
    let value = write_post_show_value(text, id)?;
    let Some(config) = value.get("myConfig").and_then(parse_my_config) else {
        return Ok(());
    };
    if config.can_in_site_candidate {
        return Ok(());
    }
    Err(candidate_refusal_error(&config.no_site_candidate_msg))
}

fn candidate_refusal_error(message: &str) -> Error {
    let trimmed = message.trim();
    let text = if trimmed.is_empty() {
        "homepage candidate submission is not allowed".to_owned()
    } else {
        trimmed.to_owned()
    };
    Error::Api {
        message: text,
        status: None,
    }
}

async fn verify_candidate_submission(ctx: &Context, id: u64) -> Result<()> {
    let text = match api::show_post_full_text(&ctx.client, id).await {
        Ok(text) => text,
        Err(err) => {
            return Err(
                finalize_ambiguous_show_err(&ctx.client, id, err, ConfirmVia::OpenApi).await,
            );
        }
    };
    let post = match parse_post_full(&text, id) {
        Ok(post) => post,
        Err(err) => {
            return Err(
                finalize_ambiguous_show_err(&ctx.client, id, err, ConfirmVia::OpenApi).await,
            );
        }
    };
    if post.in_site_candidate {
        return Ok(());
    }
    let reason = post
        .my_config
        .as_ref()
        .map_or("", |config| config.no_site_candidate_msg.as_str());
    if reason.trim().is_empty() {
        Err(Error::Api {
            message: "homepage candidate submission was not accepted".into(),
            status: None,
        })
    } else {
        Err(candidate_refusal_error(reason))
    }
}

async fn handle_delete(arg: DeleteArgs, ctx: &mut Context) -> Result<()> {
    if arg.dry_run {
        let target = urls::write_url(&format!("posts/{}", arg.id));
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "DELETE",
            &target,
            json!({ "id": arg.id }),
            &[],
        );
    }
    require_yes(arg.yes)?;
    require_openapi_token(&ctx.cache)?;
    api::write_delete_post(&ctx.client, arg.id).await?;
    if ctx.json {
        ctx.terminal.write_json(&DeletedBody {
            id: arg.id,
            deleted: true,
        })
    } else {
        ctx.terminal.writeln(format!(
            "deleted post {}",
            arg.id.to_string().bright_green()
        ))
    }
}

fn write_post_success(ctx: &mut Context, id: u64, published: bool) -> Result<()> {
    if ctx.json {
        ctx.terminal.write_json(&WritePostJson { id, published })
    } else {
        let state = if published { "published" } else { "draft" };
        ctx.terminal.writeln(format!(
            "post {id} ({state})",
            id = id.to_string().bright_green(),
            state = state.bright_cyan()
        ))
    }
}

async fn handle_list(arg: ListArgs, ctx: &mut Context) -> Result<()> {
    let write_filters = arg.include_drafts
        || arg.category_id.is_some()
        || arg.search.is_some()
        || arg.with_taxonomies;
    if write_filters && arg.name.is_some() {
        return Err(Error::Usage(
            "post list <blog> is a public OpenAPI list and cannot be combined with --include-drafts, --category-id, --search, or --with-taxonomies".into(),
        ));
    }
    if write_filters || arg.name.is_none() {
        return handle_write_list(arg, ctx).await;
    }
    let Some(name) = arg.name.as_deref() else {
        return handle_write_list(arg, ctx).await;
    };
    let post = api::list_someone_post(&ctx.client, name, &arg).await?;
    if ctx.json {
        return ctx.terminal.write_json(&post);
    }
    for item in post {
        ctx.terminal.writeln(item.into_format())?;
    }
    Ok(())
}

async fn handle_write_list(arg: ListArgs, ctx: &mut Context) -> Result<()> {
    require_openapi_token(&ctx.cache)?;
    let mut query: Vec<(&str, String)> = vec![
        ("t", "1".to_owned()),
        ("p", arg.page_index.to_string()),
        ("s", arg.page_size.to_string()),
    ];
    if let Some(search) = &arg.search {
        query.push(("search", search.clone()));
    }
    if let Some(category_id) = arg.category_id {
        query.push(("cid", category_id.to_string()));
    }
    let text = ctx
        .client
        .get(urls::write_url("posts/list"))
        .query(&query)
        .text()
        .await?;
    let mut page = parse_write_post_page(&text, arg.page_index, arg.page_size)?;
    if arg.with_taxonomies {
        enrich_write_list_taxonomies(ctx, &mut page).await?;
    }
    if ctx.json {
        return ctx.terminal.write_json(&page);
    }
    if page.items.is_empty() {
        ctx.terminal.writeln("(no posts)")?;
        return Ok(());
    }
    for item in page.items {
        ctx.terminal.writeln(item.into_format())?;
    }
    Ok(())
}

/// Fill `category_ids` / `tags` on each list item. Prefer values already on the
/// list payload; otherwise load them via the same write fetch + parse path as
/// `post show --full` (`show_post_full_text` / `parse_post_full`).
async fn enrich_write_list_taxonomies(ctx: &Context, page: &mut WritePostPage) -> Result<()> {
    for item in &mut page.items {
        if item.category_ids.is_some() && item.tags.is_some() {
            continue;
        }
        let text = match api::show_post_full_text(&ctx.client, item.id).await {
            Ok(text) => text,
            Err(err) => {
                return Err(finalize_ambiguous_show_err(
                    &ctx.client,
                    item.id,
                    err,
                    ConfirmVia::OpenApi,
                )
                .await);
            }
        };
        let post = match parse_post_full(&text, item.id) {
            Ok(post) => post,
            Err(err) => {
                return Err(finalize_ambiguous_show_err(
                    &ctx.client,
                    item.id,
                    err,
                    ConfirmVia::OpenApi,
                )
                .await);
            }
        };
        item.category_ids = Some(post.category_ids);
        item.tags = Some(post.tags);
    }
    Ok(())
}

async fn handle_comment(cmd: CommentCommand, ctx: &mut Context) -> Result<()> {
    match cmd.action {
        CommentAction::List(arg) => handle_comment_list(arg, ctx).await,
        CommentAction::Create(arg) => handle_comment_create(arg, ctx).await,
    }
}

async fn handle_comment_list(arg: CommentListArgs, ctx: &mut Context) -> Result<()> {
    let blog_app = match &arg.name {
        Some(name) => name.clone(),
        None => require_blog_app(&ctx.cache)?,
    };
    let comments = api::list_comments(&ctx.client, &blog_app, arg.id, &arg).await?;
    if ctx.json {
        return ctx.terminal.write_json(&comments);
    }
    if comments.is_empty() {
        ctx.terminal.writeln("(no comments)")?;
        return Ok(());
    }
    for comment in comments {
        ctx.terminal.writeln(comment.into_format())?;
    }
    Ok(())
}

async fn handle_comment_create(arg: CommentCreateArgs, ctx: &mut Context) -> Result<()> {
    let blog_app = match &arg.name {
        Some(name) => name.clone(),
        None => require_blog_app(&ctx.cache)?,
    };
    let target = api::comments_url(&blog_app, arg.id);
    let body_json = json!({ "body": arg.body });

    if arg.dry_run {
        return emit_dry_run(&mut ctx.terminal, ctx.json, "POST", &target, body_json, &[]);
    }

    let created_id = api::create_comment(&ctx.client, &blog_app, arg.id, &arg.body).await?;
    write_comment_created(ctx, created_id)
}

async fn handle_replay(arg: ReplayArgs, ctx: &mut Context) -> Result<()> {
    ctx.terminal.writeln_err(
        "warning: `post replay` is deprecated; use `post comment create <post-id> <body>` instead. It will be removed in the next minor release.",
    )?;
    handle_comment_create(
        CommentCreateArgs {
            id: arg.id,
            body: arg.content,
            name: arg.name,
            dry_run: false,
        },
        ctx,
    )
    .await
}

fn write_comment_created(ctx: &mut Context, created_id: Option<u64>) -> Result<()> {
    match created_id {
        Some(id) => {
            if ctx.json {
                ctx.terminal.write_json(&CommentCreatedId { id })
            } else {
                ctx.terminal
                    .writeln(format!("comment {}", id.to_string().bright_green()))
            }
        }
        None => {
            if ctx.json {
                ctx.terminal
                    .write_json(&CommentCreatedFlag { created: true })
            } else {
                ctx.terminal.writeln("comment created")
            }
        }
    }
}

async fn handle_show(arg: ShowArgs, ctx: &mut Context) -> Result<()> {
    if arg.comments {
        return handle_show_comments(arg, ctx).await;
    }
    if arg.full {
        return handle_show_full(arg, ctx).await;
    }

    let html = match api::show_post_body(&ctx.client, arg.id).await {
        Ok(html) => html,
        Err(err) => {
            return Err(
                finalize_ambiguous_show_err(&ctx.client, arg.id, err, ConfirmVia::Write).await,
            );
        }
    };
    let md = crate::shared::html_md::html_to_markdown(&html)?;
    if ctx.json {
        return ctx.terminal.write_json(&PostShowJson {
            id: arg.id,
            markdown: md,
        });
    }
    ctx.terminal.write(&md)?;
    if !md.ends_with('\n') {
        ctx.terminal.writeln("")?;
    }
    Ok(())
}

async fn handle_show_comments(arg: ShowArgs, ctx: &mut Context) -> Result<()> {
    let list_arg = CommentListArgs {
        id: arg.id,
        name: arg.name,
        page_index: arg.page_index,
        page_size: arg.page_size,
    };
    handle_comment_list(list_arg, ctx).await
}

async fn handle_show_full(arg: ShowArgs, ctx: &mut Context) -> Result<()> {
    require_openapi_token(&ctx.cache)?;
    let text = match api::show_post_full_text(&ctx.client, arg.id).await {
        Ok(text) => text,
        Err(err) => {
            return Err(
                finalize_ambiguous_show_err(&ctx.client, arg.id, err, ConfirmVia::OpenApi).await,
            );
        }
    };
    let post = match parse_post_full(&text, arg.id) {
        Ok(post) => post,
        Err(err) => {
            return Err(
                finalize_ambiguous_show_err(&ctx.client, arg.id, err, ConfirmVia::OpenApi).await,
            );
        }
    };
    if ctx.json {
        return ctx.terminal.write_json(&post);
    }
    ctx.terminal.write(post.into_human())
}

/// Peer endpoint used to confirm a post is missing when one show path is ambiguous.
enum ConfirmVia {
    /// Confirm via write `GET /posts/{id}` after a public `OpenAPI` show failure.
    Write,
    /// Confirm via `OpenAPI` body after a write `--full` show failure.
    OpenApi,
}

fn is_ambiguous_show_err(err: &Error) -> bool {
    matches!(
        err,
        Error::Api {
            status: Some(500),
            ..
        } | Error::Decode(_)
    )
}

/// Map HTTP 500 / decode to not found only when the other show endpoint confirms absence.
async fn finalize_ambiguous_show_err(
    client: &crate::shared::http::ApiClient,
    id: u64,
    err: Error,
    via: ConfirmVia,
) -> Error {
    if !is_ambiguous_show_err(&err) {
        return err;
    }
    let confirmed = match via {
        ConfirmVia::Write => api::confirm_absent_via_write(client, id).await,
        ConfirmVia::OpenApi => api::confirm_absent_via_openapi(client, id).await,
    };
    if confirmed {
        Error::NotFound(format!("post {id} not found"))
    } else {
        err
    }
}

async fn resolve_category_ids(ctx: &Context, patch: &PostPatch) -> Result<Vec<i64>> {
    let mut ids = explicit_category_ids(&patch.category_ids)?;
    if patch.category_names.is_empty() {
        return Ok(ids);
    }
    let known = api::write_category_titles(&ctx.client).await?;
    for name in &patch.category_names {
        let matched: Vec<i64> = known
            .iter()
            .filter(|(_, title)| title == name)
            .map(|(id, _)| *id)
            .collect();
        match matched.as_slice() {
            [id] => ids.push(*id),
            [] => return Err(Error::NotFound(format!("category '{name}' not found"))),
            _ => {
                return Err(Error::Usage(format!(
                    "category name '{name}' matches more than one category"
                )));
            }
        }
    }
    Ok(ids)
}

/// Parse write-API `GET /posts/{id}` JSON. Empty or `null` means not found.
/// Non-JSON bodies stay `Error::Decode` until absence is confirmed elsewhere.
fn write_post_show_value(text: &str, id: u64) -> Result<Value> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Err(Error::NotFound(format!("post {id} not found")));
    }
    serde_json::from_str(trimmed).map_err(|err| Error::Decode(err.to_string()))
}

fn blog_post_object(text: &str, id: u64) -> Result<Map<String, Value>> {
    let value = write_post_show_value(text, id)?;
    let blog_post = value
        .get("blogPost")
        .cloned()
        .ok_or_else(|| Error::NotFound(format!("post {id} not found")))?;
    if blog_post.is_null() {
        return Err(Error::NotFound(format!("post {id} not found")));
    }
    blog_post
        .as_object()
        .cloned()
        .ok_or_else(|| Error::Decode("blogPost was not an object".into()))
}

fn parse_post_full(text: &str, id: u64) -> Result<PostFullJson> {
    let value = write_post_show_value(text, id)?;
    let blog_post = value
        .get("blogPost")
        .ok_or_else(|| Error::NotFound(format!("post {id} not found")))?;
    if blog_post.is_null() {
        return Err(Error::NotFound(format!("post {id} not found")));
    }
    let obj = blog_post
        .as_object()
        .ok_or_else(|| Error::Decode("blogPost was not an object".into()))?;
    let parsed_id = json_i64(obj.get("id"))
        .and_then(|n| u64::try_from(n).ok())
        .unwrap_or(id);
    Ok(PostFullJson {
        id: parsed_id,
        title: json_str(obj, "title"),
        url: json_str(obj, "url"),
        description: json_str(obj, "description"),
        auto_description: json_str(obj, "autoDesc"),
        post_body: json_str(obj, "postBody"),
        category_ids: json_i64_array(obj.get("categoryIds")),
        tags: json_string_array(obj.get("tags")),
        site_category_id: json_i64(obj.get("siteCategoryId")),
        in_site_candidate: json_bool(obj, "inSiteCandidate")
            .or_else(|| json_bool(obj, "isInSiteCandidate"))
            .unwrap_or(false),
        is_markdown: obj
            .get("isMarkdown")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        is_draft: obj.get("isDraft").and_then(Value::as_bool).unwrap_or(false),
        access_permission: json_i64(obj.get("accessPermission")).unwrap_or(0),
        my_config: value.get("myConfig").and_then(parse_my_config),
    })
}

fn json_bool(obj: &Map<String, Value>, key: &str) -> Option<bool> {
    obj.get(key).and_then(Value::as_bool)
}

fn parse_my_config(value: &Value) -> Option<MyConfigJson> {
    let obj = value.as_object()?;
    Some(MyConfigJson {
        can_in_site_candidate: obj
            .get("canInSiteCandidate")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        no_site_candidate_msg: json_str(obj, "noSiteCandidateMsg"),
        can_in_site_home: obj
            .get("canInSiteHome")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        no_site_home_msg: json_str(obj, "noSiteHomeMsg"),
    })
}

fn parse_write_post_page(
    text: &str,
    requested_index: u64,
    fallback_size: u64,
) -> Result<WritePostPage> {
    let value: Value = serde_json::from_str(text.trim())?;
    let (items_value, reported_index, page_size, total_count) = if let Some(list) = value.as_array()
    {
        (
            list,
            requested_index,
            fallback_size,
            u64::try_from(list.len()).unwrap_or(0),
        )
    } else {
        let obj = value
            .as_object()
            .ok_or_else(|| Error::Decode("post list was not an object".into()))?;
        let list = obj
            .get("postList")
            .and_then(Value::as_array)
            .ok_or_else(|| Error::Decode("post list missing postList".into()))?;
        let index = json_i64(obj.get("pageIndex"))
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or(requested_index);
        let size = json_i64(obj.get("pageSize"))
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or(fallback_size);
        let total = json_i64(obj.get("postsCount"))
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or_else(|| u64::try_from(list.len()).unwrap_or(0));
        (list, index, size, total)
    };
    // Write API `GET /posts/list` wraps past the last page back to page 1 and
    // reports `pageIndex: 1`. Treat an out-of-range request (or a mismatched
    // reported index) as an empty page at the requested index so pagination
    // loops can stop.
    if write_list_page_out_of_range(requested_index, page_size, total_count)
        || reported_index != requested_index
    {
        return Ok(WritePostPage {
            items: Vec::new(),
            page_index: requested_index,
            page_size,
            total_count,
        });
    }
    let mut items = Vec::with_capacity(items_value.len());
    for item in items_value {
        if let Some(summary) = parse_write_summary(item) {
            items.push(summary);
        }
    }
    Ok(WritePostPage {
        items,
        page_index: requested_index,
        page_size,
        total_count,
    })
}

/// Last 1-based page for `total_count` / `page_size`, or `1` when empty.
fn write_list_last_page(page_size: u64, total_count: u64) -> u64 {
    if total_count == 0 || page_size == 0 {
        return 1;
    }
    total_count.div_ceil(page_size)
}

fn write_list_page_out_of_range(page_index: u64, page_size: u64, total_count: u64) -> bool {
    page_index == 0 || page_index > write_list_last_page(page_size, total_count)
}

fn parse_write_summary(value: &Value) -> Option<WritePostSummary> {
    let obj = value.as_object()?;
    let id = json_i64(obj.get("id")).and_then(|n| u64::try_from(n).ok())?;
    Some(WritePostSummary {
        id,
        title: json_str(obj, "title"),
        url: json_str(obj, "url"),
        is_draft: obj.get("isDraft").and_then(Value::as_bool).unwrap_or(false),
        is_published: obj
            .get("isPublished")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        is_markdown: obj
            .get("isMarkdown")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        access_permission: json_i64(obj.get("accessPermission")).unwrap_or(0),
        view_count: json_i64(obj.get("viewCount"))
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or(0),
        date_published: obj
            .get("datePublished")
            .and_then(Value::as_str)
            .map(str::to_owned),
        date_updated: obj
            .get("dateUpdated")
            .and_then(Value::as_str)
            .map(str::to_owned),
        // Write list payloads usually omit these; keep them when present so
        // `--with-taxonomies` can skip the per-id GET.
        category_ids: obj
            .contains_key("categoryIds")
            .then(|| json_i64_array(obj.get("categoryIds"))),
        tags: obj
            .contains_key("tags")
            .then(|| json_string_array(obj.get("tags"))),
    })
}

fn json_str(obj: &Map<String, Value>, key: &str) -> String {
    obj.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn json_i64_array(value: Option<&Value>) -> Vec<i64> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| json_i64(Some(item)))
        .collect()
}

fn json_string_array(value: Option<&Value>) -> Vec<String> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item(id: u64) -> String {
        format!(
            r#"{{"id":{id},"title":"Post {id}","url":"https://example.test/p/{id}","isDraft":false,"isPublished":true,"isMarkdown":true,"accessPermission":0,"viewCount":1,"datePublished":"2026-01-02T03:04:05"}}"#
        )
    }

    fn wraparound_body(page_size: u64, total_count: u64, item_count: u64) -> String {
        let items: Vec<String> = (1..=item_count).map(sample_item).collect();
        format!(
            r#"{{"pageIndex":1,"pageSize":{page_size},"postsCount":{total_count},"postList":[{}]}}"#,
            items.join(",")
        )
    }

    #[test]
    fn write_list_past_last_page_is_empty_with_requested_index() {
        // 106 posts / page size 100 → last page is 2; page 3 wraps to page 1.
        let body = wraparound_body(100, 106, 100);
        let page = parse_write_post_page(&body, 3, 100).unwrap();
        assert!(page.items.is_empty());
        assert_eq!(page.page_index, 3);
        assert_eq!(page.page_size, 100);
        assert_eq!(page.total_count, 106);
    }

    #[test]
    fn write_list_past_last_page_small_size_is_empty() {
        // 106 posts / page size 10 → last page is 11; page 12 wraps to page 1.
        let body = wraparound_body(10, 106, 10);
        let page = parse_write_post_page(&body, 12, 10).unwrap();
        assert!(page.items.is_empty());
        assert_eq!(page.page_index, 12);
        assert_eq!(page.page_size, 10);
        assert_eq!(page.total_count, 106);
    }

    #[test]
    fn write_list_in_range_page_keeps_items_and_requested_index() {
        let body = format!(
            r#"{{"pageIndex":2,"pageSize":100,"postsCount":106,"postList":[{},{}]}}"#,
            sample_item(101),
            sample_item(102)
        );
        let page = parse_write_post_page(&body, 2, 100).unwrap();
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.items[0].id, 101);
        assert_eq!(page.page_index, 2);
        assert_eq!(page.page_size, 100);
        assert_eq!(page.total_count, 106);
    }

    #[test]
    fn write_list_reported_index_mismatch_is_empty() {
        let body = wraparound_body(100, 106, 100);
        let page = parse_write_post_page(&body, 2, 100).unwrap();
        assert!(page.items.is_empty());
        assert_eq!(page.page_index, 2);
        assert_eq!(page.total_count, 106);
    }

    #[test]
    fn write_list_last_page_helpers() {
        assert_eq!(write_list_last_page(100, 106), 2);
        assert_eq!(write_list_last_page(10, 106), 11);
        assert_eq!(write_list_last_page(100, 0), 1);
        assert!(write_list_page_out_of_range(3, 100, 106));
        assert!(!write_list_page_out_of_range(2, 100, 106));
        assert!(!write_list_page_out_of_range(1, 100, 0));
        assert!(write_list_page_out_of_range(2, 100, 0));
    }

    #[test]
    fn write_show_empty_or_null_is_not_found() {
        for body in ["", "  ", "null"] {
            let err = write_post_show_value(body, 18_314_235).unwrap_err();
            match err {
                Error::NotFound(message) => {
                    assert_eq!(message, "post 18314235 not found");
                }
                other => panic!("expected NotFound for {body:?}, got {other:?}"),
            }
        }
    }

    #[test]
    fn write_show_non_json_is_decode() {
        for body in ["not-json", "<html>", "undefined"] {
            let err = write_post_show_value(body, 7).unwrap_err();
            assert!(
                matches!(err, Error::Decode(_)),
                "expected Decode for {body:?}, got {err:?}"
            );
        }
    }

    #[test]
    fn write_show_object_parses() {
        let value = write_post_show_value(r#"{"blogPost":{"id":1}}"#, 1).unwrap();
        assert!(value.get("blogPost").is_some());
    }

    #[test]
    fn ambiguous_errors_are_500_and_decode() {
        assert!(is_ambiguous_show_err(&Error::Api {
            message: "x".into(),
            status: Some(500),
        }));
        assert!(is_ambiguous_show_err(&Error::Decode("x".into())));
        assert!(!is_ambiguous_show_err(&Error::Api {
            message: "x".into(),
            status: Some(502),
        }));
        assert!(!is_ambiguous_show_err(&Error::NotFound("x".into())));
    }

    #[test]
    fn write_list_summary_omits_taxonomies_when_absent() {
        let body = wraparound_body(10, 1, 1);
        let page = parse_write_post_page(&body, 1, 10).unwrap();
        assert_eq!(page.items.len(), 1);
        assert!(page.items[0].category_ids.is_none());
        assert!(page.items[0].tags.is_none());
        let v = serde_json::to_value(&page.items[0]).unwrap();
        assert!(v.get("category_ids").is_none());
        assert!(v.get("tags").is_none());
    }

    #[test]
    fn write_list_summary_keeps_taxonomies_when_present() {
        let body = r#"{"pageIndex":1,"pageSize":10,"postsCount":1,"postList":[{"id":19903293,"title":"Agent context","url":"https://example.test/p/19903293","isDraft":false,"isPublished":true,"isMarkdown":true,"accessPermission":0,"viewCount":1,"categoryIds":[2503257],"tags":["LLM"]}]}"#;
        let page = parse_write_post_page(body, 1, 10).unwrap();
        assert_eq!(
            page.items[0].category_ids.as_deref(),
            Some(&[2_503_257][..])
        );
        assert_eq!(page.items[0].tags.as_deref(), Some(&["LLM".to_owned()][..]));
    }

    #[test]
    fn parse_post_full_taxonomies_match_issue_sample() {
        let text = r##"{"blogPost":{"id":19903293,"title":"Agent context","url":"https://example.test/p/19903293","postBody":"# Body","categoryIds":[2503257],"tags":["LLM"],"isMarkdown":true,"isDraft":false,"accessPermission":0},"myConfig":null}"##;
        let post = parse_post_full(text, 19_903_293).unwrap();
        assert_eq!(post.category_ids, vec![2_503_257]);
        assert_eq!(post.tags, vec!["LLM"]);
        assert!(!post.in_site_candidate);
    }

    #[test]
    fn parse_post_full_reads_candidate_state() {
        let text = r#"{"blogPost":{"id":7,"title":"T","url":"","postBody":"b","categoryIds":[],"tags":[],"siteCategoryId":12,"inSiteCandidate":true,"isMarkdown":true,"isDraft":false,"accessPermission":0},"myConfig":{"canInSiteCandidate":true,"noSiteCandidateMsg":"","canInSiteHome":false,"noSiteHomeMsg":""}}"#;
        let post = parse_post_full(text, 7).unwrap();
        assert!(post.in_site_candidate);
        assert_eq!(post.site_category_id, Some(12));
        assert!(post.my_config.unwrap().can_in_site_candidate);
    }

    #[test]
    fn published_post_without_candidate_permission_is_api_error() {
        let text = r#"{"blogPost":{"id":7,"isDraft":false,"isPublished":true,"inSiteCandidate":false},"myConfig":{"canInSiteCandidate":false,"noSiteCandidateMsg":"too old","canInSiteHome":false,"noSiteHomeMsg":""}}"#;
        let err = refuse_if_candidate_not_allowed(text, 7, true).unwrap_err();
        match err {
            Error::Api { message, .. } => assert_eq!(message, "too old"),
            other => panic!("expected Api, got {other:?}"),
        }
    }
}
