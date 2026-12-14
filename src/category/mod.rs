pub(crate) mod command;
pub(crate) mod model;

use owo_colors::OwoColorize;
use serde_json::json;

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
    Category, CategoryCreateBody, CreateCategoryJson, SiteCategory, dry_run_update_body,
    optional_created_id, parse_category_list, parse_site_categories,
};

const BLOG_CATEGORIES_PATH: &str = "v2/blog-category-types/1/categories";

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
    let body = CategoryCreateBody {
        title: arg.title.clone(),
        visible: !arg.hidden,
        description: arg.description.clone().unwrap_or_default(),
    };
    let target = urls::write_url("category/blog/1");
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
    require_openapi_token(&ctx.cache)?;
    let text = ctx.client.post(&target).json(&body).text().await?;
    let created = CreateCategoryJson {
        category_id: optional_created_id(&text),
        title: body.title,
        visible: body.visible,
        description: body.description,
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
            "category update requires at least one of --title, --description, --visible, --order"
                .into(),
        ));
    }
    let category_id = i64::try_from(arg.id).map_err(|_err| {
        Error::Usage(format!(
            "category id {} does not fit in a JSON number",
            arg.id
        ))
    })?;
    let target = urls::write_url(&format!("category/blog/{category_id}"));
    if arg.dry_run {
        let preview = dry_run_update_body(
            category_id,
            arg.title.as_deref(),
            arg.description.as_deref(),
            arg.visible,
            arg.order,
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
    let current = categories
        .into_iter()
        .find(|cat| cat.category_id == category_id)
        .ok_or_else(|| Error::NotFound(format!("category {category_id} not found")))?;
    let merged = merge_category(current, &arg);
    let payload = merged.to_update_body();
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
    if arg.dry_run {
        let target = urls::write_url(&format!("category/blog/{}", arg.id));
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
    let target = urls::write_url(&format!("category/blog/{}", arg.id));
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

fn merge_category(mut current: Category, arg: &UpdateArgs) -> Category {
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
    let mut line = format!("{indent}{} ({})", cat.title, cat.category_id);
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
