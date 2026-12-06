pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod model;

use owo_colors::OwoColorize;
use termimad::MadSkin;

use crate::shared::context::Context;
use crate::shared::error::{Error, Result};

use self::command::{ListArgs, PostAction, PostCommand, ReplayArgs, ShowArgs};

pub(crate) async fn endpoint(cmd: PostCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        // PostAction::Create => handle(ctx).await,
        PostAction::List(arg) => handle_list(arg, ctx).await,
        PostAction::Replay(arg) => handle_replay(arg, ctx).await,
        PostAction::Show(arg) => handle_show(arg, ctx).await,
        // PostAction::Update => handle(ctx).await,
    }
}

async fn handle_list(arg: ListArgs, ctx: &mut Context) -> Result<()> {
    let name = if let Some(n) = &arg.name {
        n
    } else {
        &ctx.cache.blog_app
    };

    let post = api::list_someone_post(&ctx.client, name, &arg).await?;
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
    let resp = api::raw_create_comment(&ctx.client, name, arg.id, &arg).await?;

    if resp.status().is_success() {
        ctx.terminal
            .writeln(format!("[Ok] {}", resp.status().bright_green()))
    } else {
        let status = resp.status().as_u16();
        let body = resp
            .text()
            .await
            .map_err(|err| Error::from(anyhow::Error::from(err)))?;
        let message = if body.is_empty() {
            format!("HTTP {status}")
        } else {
            body
        };
        // Auth/NotFound mapping from status is PR 3; keep status on Api for now.
        Err(Error::Api {
            message,
            status: Some(status),
        })
    }
}

async fn handle_show(arg: ShowArgs, ctx: &mut Context) -> Result<()> {
    let body = api::raw_show_post(&ctx.client, arg.id)
        .await?
        .text()
        .await
        .map_err(|err| Error::from(anyhow::Error::from(err)))?;

    // TODO: 优化
    // 处理快平台
    let html: String = serde_json::from_str(&body).map_err(|err| Error::Decode(err.to_string()))?;
    let md = crate::shared::html_md::html_to_markdown(&html)?;
    let mds = MadSkin::default_light();
    mds.write_text_on(&mut ctx.terminal.stdout, &md)
        .map_err(|err| Error::Io(err.to_string()))?;
    Ok(())
}

/// API 调用401,目前无法使用。
#[expect(unused, reason = "API returns 401; handler kept for future use")]
async fn handle_comments(arg: ShowArgs, ctx: &mut Context) -> Result<()> {
    let resp = api::raw_list_comments(&ctx.client, &ctx.cache.blog_app, arg.id, arg).await?;
    ctx.terminal.writeln(resp.status())?;
    ctx.terminal.writeln(
        resp.text()
            .await
            .map_err(|err| Error::from(anyhow::Error::from(err)))?,
    )
}
