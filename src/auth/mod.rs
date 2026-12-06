//!
//! 认证模块
//!

pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod model;

use owo_colors::OwoColorize;
use serde::Serialize;

use crate::shared::config::Cache;
use crate::shared::context::Context;
use crate::shared::error::{Error, Result};
use crate::shared::http::ApiClient;
use crate::shared::json_out::Page;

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
    let client = ApiClient::new(Some(&token))?;
    let user = match api::user_info(&client).await {
        Ok(user) => user,
        Err(Error::Auth(_)) => {
            return Err(Error::Auth(format!(
                "Token `{token}`错误。请输入正确的token。"
            )));
        }
        Err(err) => return Err(err),
    };

    let name = user.display_name.clone();
    let mut c: Cache = user.clone().into();
    c.token = token;
    ctx.save_cache(&c)?;

    if ctx.json {
        ctx.terminal.write_json(&user)
    } else {
        ctx.terminal
            .writeln(format!("🎉 欢迎，{}！", name.bright_green()))
    }
}

fn handle_print_token(ctx: &mut Context) -> Result<()> {
    if ctx.json {
        #[derive(Serialize)]
        struct TokenBody<'a> {
            token: &'a str,
        }
        ctx.terminal.write_json(&TokenBody {
            token: &ctx.cache.token,
        })
    } else {
        ctx.terminal
            .writeln(format!("[Token]: {}", ctx.cache.token.bright_green()))
    }
}

async fn user_info(ctx: &mut Context) -> Result<()> {
    let user = api::user_info(&ctx.client).await?;
    let c: Cache = user.clone().into();
    ctx.save_cache(&c)?;
    if ctx.json {
        ctx.terminal.write_json(&user)
    } else {
        ctx.terminal.writeln(user.format_user_info())
    }
}

fn handle_logout(ctx: &mut Context) -> Result<()> {
    ctx.clean()?;
    if ctx.json {
        #[derive(Serialize)]
        struct LoggedOut {
            logged_out: bool,
        }
        ctx.terminal.write_json(&LoggedOut { logged_out: true })
    } else {
        Ok(())
    }
}

async fn handle_followers(ctx: &mut Context, arg: FollowArg) -> Result<()> {
    let followers = api::user_followers(&ctx.client, &arg).await?;

    if ctx.json {
        return ctx.terminal.write_json(&Page {
            items: &followers.items,
            page_index: arg.page_index,
            page_size: arg.page_size,
            total_count: followers.total_count,
        });
    }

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

    if ctx.json {
        return ctx.terminal.write_json(&Page {
            items: &following.items,
            page_index: arg.page_index,
            page_size: arg.page_size,
            total_count: following.total_count,
        });
    }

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
