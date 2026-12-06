pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod model;

use owo_colors::OwoColorize;
use termimad::MadSkin;

use crate::shared::context::Context;
use crate::shared::error::{Error, Result};
use crate::shared::json_out::IdBody;

use self::command::{ListArgs, PostAction, PostCommand, ReplayArgs, ShowArgs};
use self::model::PostShowJson;

pub(crate) async fn endpoint(cmd: PostCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        PostAction::List(arg) => handle_list(arg, ctx).await,
        PostAction::Replay(arg) => handle_replay(arg, ctx).await,
        PostAction::Show(arg) => handle_show(arg, ctx).await,
    }
}

async fn handle_list(arg: ListArgs, ctx: &mut Context) -> Result<()> {
    let name = if let Some(n) = &arg.name {
        n
    } else {
        &ctx.cache.blog_app
    };

    let post = api::list_someone_post(&ctx.client, name, &arg).await?;
    if ctx.json {
        return ctx.terminal.write_json(&post);
    }
    for i in post {
        ctx.terminal.writeln(i.into_format())?;
    }
    Ok(())
}

async fn handle_replay(arg: ReplayArgs, ctx: &mut Context) -> Result<()> {
    let name = if let Some(n) = &arg.name {
        n
    } else {
        &ctx.cache.blog_app
    };
    let status = api::create_comment(&ctx.client, name, arg.id, &arg).await?;
    if ctx.json {
        ctx.terminal.write_json(&IdBody { id: arg.id })
    } else {
        ctx.terminal
            .writeln(format!("[Ok] {}", status.bright_green()))
    }
}

async fn handle_show(arg: ShowArgs, ctx: &mut Context) -> Result<()> {
    let html = api::show_post_body(&ctx.client, arg.id).await?;
    let md = crate::shared::html_md::html_to_markdown(&html)?;
    if ctx.json {
        return ctx.terminal.write_json(&PostShowJson {
            id: arg.id,
            markdown: md,
        });
    }
    let mds = MadSkin::default_light();
    mds.write_text_on(&mut ctx.terminal.stdout, &md)
        .map_err(|err| Error::Io(err.to_string()))?;
    Ok(())
}

/// API 调用401,目前无法使用。
#[expect(unused, reason = "API returns 401; handler kept for future use")]
async fn handle_comments(arg: ShowArgs, ctx: &mut Context) -> Result<()> {
    let value = api::list_comments(&ctx.client, &ctx.cache.blog_app, arg.id, arg).await?;
    if ctx.json {
        ctx.terminal.write_json(&value)
    } else {
        ctx.terminal.writeln(
            serde_json::to_string_pretty(&value).map_err(|err| Error::Decode(err.to_string()))?,
        )
    }
}
