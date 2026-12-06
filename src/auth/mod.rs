//!
//! 认证模块
//!

pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod model;

use owo_colors::OwoColorize;
use reqwest::header::{AUTHORIZATION, HeaderMap};
use reqwest::{ClientBuilder, StatusCode};

use crate::shared::config::Cache;
use crate::shared::context::Context;
use crate::shared::error::{Error, Result};
use crate::shared::http::IntoNoParseResult;

use self::command::{FollowArg, UserAction, UserCommand};

pub(crate) async fn endpoint(cmd: UserCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        UserAction::Follower(arg) => handle_followers(ctx, arg).await,
        UserAction::Following(arg) => handle_following(ctx, arg).await,
        UserAction::Login { token } => handle_login(token, ctx).await,
        UserAction::Logout => handle_logout(ctx),
        UserAction::Status => user_info(ctx).await,
        UserAction::Token => handle_print_token(ctx),
    }
}

async fn handle_login(token: String, ctx: &mut Context) -> Result<()> {
    let header_value = format!("Bearer {token}");
    let mut header = HeaderMap::new();
    header.insert(
        AUTHORIZATION,
        header_value
            .parse()
            .map_err(|err| Error::Auth(format!("invalid Authorization header: {err}")))?,
    );

    let client = ClientBuilder::new()
        .default_headers(header)
        .build()
        .map_err(|err| Error::from(anyhow::Error::from(err)))?;
    let resp = api::raw_user_info(&client).await?;

    if resp.status() == StatusCode::UNAUTHORIZED {
        return Err(Error::Auth(format!(
            "Token `{token}`错误。请输入正确的token。"
        )));
    }

    if resp.status().is_success() {
        let p = resp
            .json::<model::UserInfo>()
            .await
            .map_err(|err| Error::from(anyhow::Error::from(err)))?;
        let name = p.display_name.clone();

        let mut c: Cache = p.into();
        c.token = token;
        ctx.save_cache(&c)?;

        ctx.terminal
            .writeln(format!("🎉 欢迎，{}！", name.bright_green()))?;
    } else {
        let status = resp.status().as_u16();
        let r = resp.into_no_parse_result().await?;
        return Err(Error::Api {
            message: r.into_format(),
            status: Some(status),
        });
    }
    Ok(())
}

fn handle_print_token(ctx: &mut Context) -> Result<()> {
    ctx.terminal
        .writeln(format!("[Token]: {}", ctx.cache.token.bright_green()))
}

async fn user_info(ctx: &mut Context) -> Result<()> {
    let user = api::user_info(&ctx.client).await?;
    let c: Cache = user.clone().into();
    ctx.save_cache(&c)?;
    ctx.terminal.writeln(user.format_user_info())
}

fn handle_logout(ctx: &Context) -> Result<()> {
    ctx.clean()
}

async fn handle_followers(ctx: &mut Context, arg: FollowArg) -> Result<()> {
    let followers = api::user_followers(&ctx.client, &arg).await?;

    ctx.terminal.writeln(
        format!(
            "{} 人关注了您, 当前{}页，每页数量{}",
            followers.total_count, arg.page_index, arg.page_size
        )
        .bright_green(),
    )?;

    for f in &followers.items {
        ctx.terminal.writeln(f.as_format())?;
    }
    Ok(())
}

async fn handle_following(ctx: &mut Context, arg: FollowArg) -> Result<()> {
    let following = api::user_following(&ctx.client, &arg).await?;
    ctx.terminal.writeln(
        format!(
            "您关注了 {} 人, 当前{}页，每页数量{}",
            following.total_count, arg.page_index, arg.page_size
        )
        .bright_green(),
    )?;
    for f in &following.items {
        ctx.terminal.writeln(f.as_format())?;
    }
    Ok(())
}
