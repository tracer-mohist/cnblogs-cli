//!
//! 认证模块
//!

pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod model;

use owo_colors::OwoColorize;
use serde::Serialize;

use crate::shared::config::{
    Cache, ENV_OPENAPI_TOKEN, TokenSource, configured_metaweblog_username, require_openapi_token,
    resolve_openapi_token,
};
use crate::shared::context::Context;
use crate::shared::error::{Error, Result};
use crate::shared::http::ApiClient;
use crate::shared::json_out::Page;

use self::command::{FollowArg, UserAction, UserCommand};
use self::model::UserInfo;

pub(crate) async fn endpoint(cmd: UserCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        UserAction::Follower(arg) => handle_followers(ctx, arg).await,
        UserAction::Following(arg) => handle_following(ctx, arg).await,
        UserAction::Login {
            token,
            metaweblog_token,
            metaweblog_username,
        } => handle_login(token, metaweblog_token, metaweblog_username, ctx).await,
        UserAction::Logout => handle_logout(ctx),
        UserAction::Status => handle_status(ctx).await,
        UserAction::Token => handle_print_token(ctx),
    }
}

async fn handle_login(
    token: Option<String>,
    metaweblog_token: Option<String>,
    metaweblog_username: Option<String>,
    ctx: &mut Context,
) -> Result<()> {
    if token.is_none() && metaweblog_token.is_none() && metaweblog_username.is_none() {
        return Err(Error::Usage(
            "provide an OpenAPI token, --metaweblog-token, and/or --metaweblog-username.".into(),
        ));
    }

    let saved_token = metaweblog_token.is_some();
    let saved_username = metaweblog_username.is_some();
    let mut cache = ctx.cache.clone();

    if let Some(pat) = token {
        let client = ApiClient::builder()
            .token(Some(pat.as_str()))
            .https_only(crate::shared::urls::https_only())
            .build()?;
        let user = match api::user_info(&client).await {
            Ok(user) => user,
            Err(Error::Auth(_)) => {
                return Err(Error::Auth(format!(
                    "Token `{pat}` 错误。请输入正确的 OpenAPI PAT。"
                )));
            }
            Err(err) => return Err(err),
        };

        let name = user.display_name.clone();
        cache.apply_user_info(&user);
        cache.token = pat;
        merge_optional_metaweblog(&mut cache, metaweblog_token, metaweblog_username);
        ctx.save_cache(&cache)?;
        ctx.cache = cache;
        ctx.refresh_openapi_client()?;

        if ctx.json {
            ctx.terminal.write_json(&user)
        } else {
            ctx.terminal
                .writeln(format!("🎉 欢迎，{}！", name.bright_green()))
        }
    } else {
        // MetaWeblog-only update: merge into existing file credentials.
        merge_optional_metaweblog(&mut cache, metaweblog_token, metaweblog_username);
        ctx.save_cache(&cache)?;
        ctx.cache = cache;

        if ctx.json {
            #[derive(Serialize)]
            struct MetaweblogSaved {
                #[serde(skip_serializing_if = "skip_false")]
                metaweblog_token_saved: bool,
                #[serde(skip_serializing_if = "skip_false")]
                metaweblog_username_saved: bool,
            }
            ctx.terminal.write_json(&MetaweblogSaved {
                metaweblog_token_saved: saved_token,
                metaweblog_username_saved: saved_username,
            })
        } else if saved_token && saved_username {
            ctx.terminal
                .writeln("Saved MetaWeblog token and username to ~/.cnblogs/token.".bright_green())
        } else if saved_username {
            ctx.terminal
                .writeln("Saved MetaWeblog username to ~/.cnblogs/token.".bright_green())
        } else {
            ctx.terminal
                .writeln("已保存 MetaWeblog token 到 ~/.cnblogs/token。".bright_green())
        }
    }
}

/// Write `MetaWeblog` fields only when the login flag was present.
fn merge_optional_metaweblog(
    cache: &mut Cache,
    metaweblog_token: Option<String>,
    metaweblog_username: Option<String>,
) {
    if let Some(token) = metaweblog_token {
        cache.metaweblog_token = token;
    }
    if let Some(username) = metaweblog_username {
        cache.metaweblog_username = username;
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if requires fn(&T) -> bool"
)]
const fn skip_false(value: &bool) -> bool {
    !*value
}

fn handle_print_token(ctx: &mut Context) -> Result<()> {
    let (token, source) = require_openapi_token(&ctx.cache)?;
    if ctx.json {
        #[derive(Serialize)]
        struct TokenBody<'a> {
            token: &'a str,
            token_source: TokenSource,
        }
        ctx.terminal.write_json(&TokenBody {
            token: &token,
            token_source: source,
        })
    } else {
        ctx.terminal.writeln(format!(
            "[Token] ({source}): {token}",
            source = source.as_str().bright_cyan(),
            token = token.bright_green()
        ))
    }
}

async fn handle_status(ctx: &mut Context) -> Result<()> {
    let (token, source) = resolve_openapi_token(&ctx.cache);
    if token.is_none() {
        return write_status_unauthenticated(ctx, source);
    }

    // Ensure client matches effective token (env may differ from startup file).
    ctx.refresh_openapi_client()?;
    let user = api::user_info(&ctx.client).await?;

    // Preserve OpenAPI + MetaWeblog secrets already on disk / in memory.
    let mut cache = ctx.cache.clone();
    cache.apply_user_info(&user);
    ctx.save_cache(&cache)?;
    ctx.cache = cache;

    write_status_authenticated(ctx, source, &user)
}

fn write_status_unauthenticated(ctx: &mut Context, source: TokenSource) -> Result<()> {
    let metaweblog_username = configured_metaweblog_username(&ctx.cache);
    if ctx.json {
        #[derive(Serialize)]
        struct StatusBody<'a> {
            authenticated: bool,
            token_source: TokenSource,
            #[serde(skip_serializing_if = "Option::is_none")]
            metaweblog_username: Option<&'a str>,
        }
        ctx.terminal.write_json(&StatusBody {
            authenticated: false,
            token_source: source,
            metaweblog_username: metaweblog_username.as_deref(),
        })
    } else {
        ctx.terminal.writeln(format!(
            "未登录。请设置环境变量 {ENV_OPENAPI_TOKEN}，或运行 `cnblogs user login <token>`。"
        ))?;
        write_configured_metaweblog_username(ctx, metaweblog_username.as_deref())
    }
}

fn write_status_authenticated(
    ctx: &mut Context,
    source: TokenSource,
    user: &UserInfo,
) -> Result<()> {
    let metaweblog_username = configured_metaweblog_username(&ctx.cache);
    if ctx.json {
        #[derive(Serialize)]
        struct StatusBody<'a> {
            authenticated: bool,
            token_source: TokenSource,
            #[serde(flatten)]
            user: &'a UserInfo,
            #[serde(skip_serializing_if = "Option::is_none")]
            metaweblog_username: Option<&'a str>,
        }
        ctx.terminal.write_json(&StatusBody {
            authenticated: true,
            token_source: source,
            user,
            metaweblog_username: metaweblog_username.as_deref(),
        })
    } else {
        ctx.terminal.writeln(format!(
            "已登录（token_source={}）",
            source.as_str().bright_cyan()
        ))?;
        ctx.terminal.writeln(user.format_user_info())?;
        write_configured_metaweblog_username(ctx, metaweblog_username.as_deref())
    }
}

fn write_configured_metaweblog_username(ctx: &mut Context, configured: Option<&str>) -> Result<()> {
    if let Some(name) = configured {
        ctx.terminal.writeln(format!("MetaWeblog username: {name}"))
    } else {
        Ok(())
    }
}

fn handle_logout(ctx: &mut Context) -> Result<()> {
    ctx.clean()?;
    ctx.cache = Cache::default();
    ctx.refresh_openapi_client()?;
    if ctx.json {
        #[derive(Serialize)]
        struct LoggedOut {
            logged_out: bool,
        }
        ctx.terminal.write_json(&LoggedOut { logged_out: true })
    } else {
        ctx.terminal.writeln(
            "已清除 ~/.cnblogs/token（环境变量 CNBLOGS_TOKEN / CNBLOGS_METAWEBLOG_TOKEN / CNBLOGS_METAWEBLOG_USERNAME / CNBLOGS_BLOG_APP 不受影响）。",
        )
    }
}

async fn handle_followers(ctx: &mut Context, arg: FollowArg) -> Result<()> {
    require_openapi_token(&ctx.cache)?;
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
    require_openapi_token(&ctx.cache)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::config::Cache;

    #[test]
    fn status_refresh_preserves_openapi_and_metaweblog_tokens() {
        let user = UserInfo {
            user_id: "u".into(),
            space_user_id: 1,
            account_id: 42,
            blog_id: 7,
            display_name: "Ada".into(),
            face: String::new(),
            avatar: String::new(),
            seniority: String::new(),
            blog_app: "ada".into(),
            following_count: 0,
            follower_count: 0,
            is_vip: false,
            joined: "2020-01-01".into(),
        };

        let mut cache = Cache {
            id: 1,
            blog_id: 2,
            blog_app: "old".into(),
            username: "Old".into(),
            token: "file-pat".into(),
            metaweblog_token: "file-mw".into(),
            metaweblog_username: "file-login".into(),
        };
        cache.apply_user_info(&user);

        assert_eq!(cache.token, "file-pat");
        assert_eq!(cache.metaweblog_token, "file-mw");
        assert_eq!(cache.metaweblog_username, "file-login");
        assert_eq!(cache.id, 42);
        assert_eq!(cache.blog_app, "ada");
        assert_eq!(cache.username, "Ada");
    }

    #[test]
    fn login_merge_preserves_omitted_metaweblog_fields() {
        let mut cache = Cache {
            metaweblog_token: "keep-mw".into(),
            metaweblog_username: "keep-login".into(),
            ..Cache::default()
        };
        merge_optional_metaweblog(&mut cache, None, None);
        assert_eq!(cache.metaweblog_token, "keep-mw");
        assert_eq!(cache.metaweblog_username, "keep-login");

        merge_optional_metaweblog(&mut cache, Some("new-mw".into()), None);
        assert_eq!(cache.metaweblog_token, "new-mw");
        assert_eq!(cache.metaweblog_username, "keep-login");

        merge_optional_metaweblog(&mut cache, None, Some("new-login".into()));
        assert_eq!(cache.metaweblog_token, "new-mw");
        assert_eq!(cache.metaweblog_username, "new-login");
    }

    #[test]
    fn from_user_info_does_not_invent_secrets() {
        let user = UserInfo {
            user_id: "u".into(),
            space_user_id: 1,
            account_id: 42,
            blog_id: 7,
            display_name: "Ada".into(),
            face: String::new(),
            avatar: String::new(),
            seniority: String::new(),
            blog_app: "ada".into(),
            following_count: 0,
            follower_count: 0,
            is_vip: false,
            joined: "2020-01-01".into(),
        };
        let cache = Cache::from(user);
        assert_eq!(cache.token, "");
        assert_eq!(cache.metaweblog_token, "");
        assert_eq!(cache.metaweblog_username, "");
    }
}
