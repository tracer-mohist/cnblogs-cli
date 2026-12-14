pub(crate) mod command;
pub(crate) mod model;

use owo_colors::OwoColorize;

use crate::shared::config::require_openapi_token;
use crate::shared::context::Context;
use crate::shared::error::{Error, Result};
use crate::shared::json_out::DeletedBody;
use crate::shared::urls;
use crate::shared::write_guard::{emit_dry_run, emit_dry_run_with_unchanged, require_yes};

use self::command::{
    CategoryAction, CategoryCommand, CreateArgs, DeleteArgs, ListArgs, UpdateArgs,
};
use self::model::{
    Category, CategoryCreateBody, CreateCategoryJson, DeletePreview, ParentPatch, SiteCategory,
    dry_run_update_body, optional_created_id, parent_id_from_cli, parse_category_list,
    parse_post_ids_page, parse_site_categories, validate_parent_choice,
};

const BLOG_CATEGORIES_PATH: &str = "v2/blog-category-types/1/categories";
/// Blog-post category type id used by create (`POST …/blog/1`) and delete
/// (`DELETE …/blog/1/{id}`); matches write.cnblogs.com SPA `BlogCategoryType`.
const BLOG_CATEGORY_TYPE: i64 = 1;
const POST_LIST_PAGE_SIZE: u64 = 100;

pub(crate) async fn endpoint(cmd: CategoryCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        CategoryAction::List(arg) => handle_list(arg, ctx).await,
        CategoryAction::Create(arg) => handle_create(arg, ctx).await,
        CategoryAction::Update(arg) => handle_update(arg, ctx).await,
        CategoryAction::Delete(arg) => handle_delete(arg, ctx).await,
    }
}

async fn handle_list(arg: ListArgs, ctx: &mut Context) -> Result<()> {
    require_openapi_token(&ctx.cache)?;
    if arg.site {
        let text = ctx
            .client
            .get(urls::write_url("category/site"))
            .text()
            .await?;
        let categories = parse_site_categories(&text)?;
        return write_site_list(ctx, &categories);
    }
    let categories = fetch_blog_categories(ctx).await?;
    write_blog_list(ctx, &categories)
}

async fn handle_create(arg: CreateArgs, ctx: &mut Context) -> Result<()> {
    let parent_id = match arg.parent_id {
        Some(raw) => parent_id_from_cli(raw)?,
        None => None,
    };
    let needs_parent_check = parent_id.is_some();
    if needs_parent_check || !arg.dry_run {
        require_openapi_token(&ctx.cache)?;
    }
    if needs_parent_check {
        let categories = fetch_blog_categories(ctx).await?;
        validate_parent_choice(&categories, None, parent_id)?;
    }
    let body = CategoryCreateBody {
        title: arg.title.clone(),
        visible: !arg.hidden,
        description: arg.description.clone().unwrap_or_default(),
        parent_id,
    };
    let target = urls::write_url(&format!("category/blog/{BLOG_CATEGORY_TYPE}"));
    if arg.dry_run {
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "POST",
            &target,
            serde_json::to_value(&body)?,
            &[],
        );
    }
    let text = ctx.client.post(&target).json(&body).text().await?;
    let created = CreateCategoryJson {
        category_id: optional_created_id(&text),
        title: body.title,
        visible: body.visible,
        description: body.description,
        parent_id: body.parent_id,
    };
    if ctx.json {
        ctx.terminal.write_json(&created)
    } else {
        let id = match created.category_id {
            Some(n) => format!(" ({n})"),
            None => String::new(),
        };
        ctx.terminal.writeln(format!(
            "category {title}{id}",
            title = created.title.bright_green(),
        ))
    }
}

async fn handle_update(arg: UpdateArgs, ctx: &mut Context) -> Result<()> {
    if !arg.has_change() {
        return Err(Error::Usage(
            "category update requires at least one of --title, --description, --visible, --order, --parent-id"
                .into(),
        ));
    }
    let category_id = i64::try_from(arg.id).map_err(|_err| {
        Error::Usage(format!(
            "category id {} does not fit in a JSON number",
            arg.id
        ))
    })?;
    let parent_patch = match arg.parent_id {
        Some(raw) => match parent_id_from_cli(raw)? {
            Some(id) => ParentPatch::Set(id),
            None => ParentPatch::Clear,
        },
        None => ParentPatch::Unchanged,
    };
    let target = urls::write_url(&format!("category/blog/{category_id}"));

    // Dry-run without --parent-id stays offline. With --parent-id > 0, validate
    // against a read-only category list before printing the plan.
    if arg.dry_run {
        if let ParentPatch::Set(parent) = parent_patch {
            if parent == category_id {
                return Err(Error::Usage(format!(
                    "category {category_id} cannot be its own parent"
                )));
            }
            require_openapi_token(&ctx.cache)?;
            let categories = fetch_blog_categories(ctx).await?;
            validate_parent_choice(&categories, Some(category_id), Some(parent))?;
        }
        let preview = dry_run_update_body(
            category_id,
            arg.title.as_deref(),
            arg.description.as_deref(),
            arg.visible,
            arg.order,
            parent_patch,
        );
        return emit_dry_run_with_unchanged(
            &mut ctx.terminal,
            ctx.json,
            "PUT",
            &target,
            preview.body,
            preview.unchanged_fields.as_slice(),
            &[],
        );
    }

    require_openapi_token(&ctx.cache)?;
    let categories = fetch_blog_categories(ctx).await?;
    if parent_patch.is_set() {
        validate_parent_choice(&categories, Some(category_id), parent_patch.as_option())?;
    }
    let current = categories
        .into_iter()
        .find(|cat| cat.category_id == category_id)
        .ok_or_else(|| Error::NotFound(format!("category {category_id} not found")))?;
    let merged = merge_category(current, &arg, parent_patch);
    let payload = merged.to_update_body(parent_patch.is_set());
    ctx.client.put(&target).json(&payload).status().await?;
    if ctx.json {
        ctx.terminal.write_json(&merged)
    } else {
        ctx.terminal.writeln(format!(
            "category {title} ({id})",
            title = merged.title.bright_green(),
            id = merged.category_id.to_string().bright_cyan()
        ))
    }
}

async fn handle_delete(arg: DeleteArgs, ctx: &mut Context) -> Result<()> {
    let category_id = i64::try_from(arg.id).map_err(|_err| {
        Error::Usage(format!(
            "category id {} does not fit in a JSON number",
            arg.id
        ))
    })?;
    // Official write SPA: DELETE /api/category/blog/{type}/{id} (type 1 = blog).
    let target = urls::write_url(&format!("category/blog/{BLOG_CATEGORY_TYPE}/{category_id}"));

    // Dry-run: read-only preview (GETs only). Never sends DELETE.
    if arg.dry_run {
        require_openapi_token(&ctx.cache)?;
        let preview = fetch_delete_preview(ctx, category_id).await?;
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "DELETE",
            &target,
            preview.dry_run_body(),
            &[],
        );
    }

    require_yes(arg.yes)?;
    require_openapi_token(&ctx.cache)?;
    let preview = fetch_delete_preview(ctx, category_id).await?;
    refuse_non_empty_without_force(&preview, arg.force)?;
    ctx.client.delete(&target).status().await?;
    if ctx.json {
        ctx.terminal.write_json(&DeletedBody {
            id: arg.id,
            deleted: true,
        })
    } else {
        ctx.terminal.writeln(format!(
            "deleted category {}",
            arg.id.to_string().bright_green()
        ))
    }
}

pub(crate) async fn fetch_blog_categories(ctx: &Context) -> Result<Vec<Category>> {
    let text = ctx
        .client
        .get(urls::write_url(BLOG_CATEGORIES_PATH))
        .text()
        .await?;
    parse_category_list(&text)
}

async fn fetch_delete_preview(ctx: &Context, category_id: i64) -> Result<DeletePreview> {
    let categories = fetch_blog_categories(ctx).await?;
    let category = categories
        .into_iter()
        .find(|cat| cat.category_id == category_id)
        .ok_or_else(|| Error::NotFound(format!("category {category_id} not found")))?;
    let post_ids = fetch_category_post_ids(ctx, category_id, category.item_count).await?;
    Ok(DeletePreview { category, post_ids })
}

async fn fetch_category_post_ids(
    ctx: &Context,
    category_id: i64,
    item_count: i64,
) -> Result<Vec<u64>> {
    let mut ids = Vec::new();
    let mut page = 1_u64;
    let expected = u64::try_from(item_count.max(0)).unwrap_or(0);
    loop {
        let query = [
            ("t", "1".to_owned()),
            ("p", page.to_string()),
            ("s", POST_LIST_PAGE_SIZE.to_string()),
            ("cid", category_id.to_string()),
        ];
        let text = ctx
            .client
            .get(urls::write_url("posts/list"))
            .query(&query)
            .text()
            .await?;
        let (page_ids, total_count) = parse_post_ids_page(&text)?;
        if page_ids.is_empty() {
            break;
        }
        let page_len = u64::try_from(page_ids.len()).unwrap_or(u64::MAX);
        ids.extend(page_ids);
        let collected = u64::try_from(ids.len()).unwrap_or(u64::MAX);
        let done_by_total = total_count > 0 && collected >= total_count;
        let done_by_count = expected > 0 && collected >= expected;
        if done_by_total || done_by_count || page_len < POST_LIST_PAGE_SIZE {
            break;
        }
        page = page.saturating_add(1);
        if page > 1_000 {
            break;
        }
    }
    Ok(ids)
}

fn refuse_non_empty_without_force(preview: &DeletePreview, force: bool) -> Result<()> {
    if preview.category.item_count <= 0 || force {
        return Ok(());
    }
    let ids = preview
        .post_ids
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    Err(Error::Usage(format!(
        "refusing to delete non-empty category {id} (item_count={count}, post_ids=[{ids}]); pass --force with --yes (server effect on member posts is unverified offline)",
        id = preview.category.category_id,
        count = preview.category.item_count,
    )))
}

fn merge_category(mut current: Category, arg: &UpdateArgs, parent_patch: ParentPatch) -> Category {
    if let Some(title) = &arg.title {
        current.title.clone_from(title);
    }
    if let Some(description) = &arg.description {
        current.description.clone_from(description);
    }
    if let Some(visible) = arg.visible {
        current.visible = visible;
    }
    if let Some(order) = arg.order {
        current.order = order;
    }
    match parent_patch {
        ParentPatch::Unchanged => {}
        ParentPatch::Clear => current.parent_id = None,
        ParentPatch::Set(id) => current.parent_id = Some(id),
    }
    current
}

fn write_blog_list(ctx: &mut Context, categories: &[Category]) -> Result<()> {
    if ctx.json {
        return ctx.terminal.write_json(&categories);
    }
    if categories.is_empty() {
        ctx.terminal.writeln("(no categories)")?;
        return Ok(());
    }
    let roots = blog_list_roots(categories);
    for cat in roots {
        write_blog_human(ctx, categories, cat, 0)?;
    }
    Ok(())
}

/// Root rows: no parent, or a parent id that is not in this list (orphan).
fn blog_list_roots(categories: &[Category]) -> Vec<&Category> {
    let mut roots: Vec<&Category> = categories
        .iter()
        .filter(|cat| match cat.parent_id {
            None => true,
            Some(parent) => !categories.iter().any(|other| other.category_id == parent),
        })
        .collect();
    sort_categories_by_order(&mut roots);
    roots
}

fn children_of(categories: &[Category], parent_id: i64) -> Vec<&Category> {
    let mut children: Vec<&Category> = categories
        .iter()
        .filter(|cat| cat.parent_id == Some(parent_id))
        .collect();
    sort_categories_by_order(&mut children);
    children
}

fn sort_categories_by_order(categories: &mut [&Category]) {
    categories.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.category_id.cmp(&b.category_id))
    });
}

fn write_blog_human(
    ctx: &mut Context,
    categories: &[Category],
    cat: &Category,
    depth: usize,
) -> Result<()> {
    let indent = "  ".repeat(depth);
    let mut line = format!(
        "{indent}{} ({}) [{count} posts]",
        cat.title,
        cat.category_id,
        count = cat.item_count
    );
    if !cat.description.is_empty() && cat.description != cat.title {
        line = format!("{line} - {}", cat.description);
    }
    if !cat.visible {
        line.push_str(" [hidden]");
    }
    ctx.terminal.writeln(line)?;
    for child in children_of(categories, cat.category_id) {
        write_blog_human(ctx, categories, child, depth.saturating_add(1))?;
    }
    Ok(())
}

fn write_site_list(ctx: &mut Context, categories: &[SiteCategory]) -> Result<()> {
    if ctx.json {
        return ctx.terminal.write_json(&categories);
    }
    if categories.is_empty() {
        ctx.terminal.writeln("(no site categories)")?;
        return Ok(());
    }
    for cat in categories {
        write_site_human(ctx, cat, 0)?;
    }
    Ok(())
}

fn write_site_human(ctx: &mut Context, cat: &SiteCategory, depth: usize) -> Result<()> {
    let indent = "  ".repeat(depth);
    ctx.terminal
        .writeln(format!("{indent}{} ({})", cat.title, cat.id))?;
    for child in &cat.children {
        write_site_human(ctx, child, depth.saturating_add(1))?;
    }
    Ok(())
}
