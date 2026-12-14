//! Auth / user commands.
//!

pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod model;

use std::io::{IsTerminal, Read};

use owo_colors::OwoColorize;
use serde::Serialize;
use serde_json::json;

use crate::shared::config::{
    Cache, ENV_BLOG_APP, ENV_OPENAPI_TOKEN, TokenSource, env_openapi_token, require_openapi_token,
    resolve_openapi_token,
};
use crate::shared::context::Context;
use crate::shared::error::{Error, Result};
use crate::shared::http::ApiClient;
use crate::shared::json_out::Page;
use crate::shared::write_guard::emit_dry_run;

use self::command::{FollowArg, UserAction, UserCommand};
use self::model::UserInfo;

/// Credential-file target shown in login/logout `--dry-run` reports.
const CREDENTIAL_TARGET: &str = "~/.cnblogs/token";

pub(crate) async fn endpoint(cmd: UserCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        UserAction::Follower(arg) => handle_followers(ctx, arg).await,
        UserAction::Following(arg) => handle_following(ctx, arg).await,
        UserAction::Login { dry_run } => handle_login(ctx, dry_run).await,
        UserAction::Logout { dry_run } => handle_logout(ctx, dry_run),
        UserAction::Status => handle_status(ctx).await,
        UserAction::Token { reveal } => handle_print_token(ctx, reveal),
    }
}

/// Resolve a login secret without placing it on argv: env first, else stdin.
fn resolve_login_token() -> Result<String> {
    if let Some(token) = env_openapi_token() {
        return Ok(token);
    }

    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Err(Error::Usage(format!(
            "provide an OpenAPI token via {ENV_OPENAPI_TOKEN} or pipe it on stdin (do not pass the secret on argv)"
        )));
    }

    let mut buf = String::new();
    stdin
        .lock()
        .read_to_string(&mut buf)
        .map_err(|err| Error::Io(format!("failed to read token from stdin: {err}")))?;
    let token = buf.trim();
    if token.is_empty() {
        return Err(Error::Usage(format!(
            "stdin token is empty; set {ENV_OPENAPI_TOKEN} or pipe a non-empty token (do not pass the secret on argv)"
        )));
    }
    Ok(token.to_owned())
}

async fn handle_login(ctx: &mut Context, dry_run: bool) -> Result<()> {
    let token = resolve_login_token()?;

    if dry_run {
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "PUT",
            CREDENTIAL_TARGET,
            json!({ "token": token }),
            &[&token],
        );
    }

    let client = ApiClient::builder()
        .token(Some(token.as_str()))
        .https_only(crate::shared::urls::https_only())
        .build()?;
    let user = match api::user_info(&client).await {
        Ok(user) => user,
        Err(Error::Auth(_)) => {
            return Err(Error::Auth(
                "OpenAPI token was rejected. Check CNBLOGS_TOKEN or run `cnblogs user login`."
                    .into(),
            ));
        }
        Err(err) => return Err(err),
    };

    let name = user.display_name.clone();
    let mut cache = ctx.cache.clone();
    cache.apply_user_info(&user);
    cache.token = token;
    ctx.save_cache(&cache)?;
    ctx.cache = cache;
    ctx.refresh_openapi_client()?;

    if ctx.json {
        ctx.terminal.write_json(&user)
    } else {
        ctx.terminal
            .writeln(format!("logged in as {}", name.bright_green()))
    }
}

fn handle_print_token(ctx: &mut Context, reveal: bool) -> Result<()> {
    if !reveal {
        return Err(Error::Usage(
            "refusing to print the secret without --reveal (prefer `user status`)".into(),
        ));
    }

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

    // Preserve the OpenAPI token already on disk / in memory.
    let mut cache = ctx.cache.clone();
    cache.apply_user_info(&user);
    ctx.save_cache(&cache)?;
    ctx.cache = cache;

    write_status_authenticated(ctx, source, &user)
}

fn write_status_unauthenticated(ctx: &mut Context, source: TokenSource) -> Result<()> {
    if ctx.json {
        #[derive(Serialize)]
        struct StatusBody {
            authenticated: bool,
            token_source: TokenSource,
        }
        ctx.terminal.write_json(&StatusBody {
            authenticated: false,
            token_source: source,
        })
    } else {
        ctx.terminal.writeln(format!(
            "Not logged in. Set {ENV_OPENAPI_TOKEN}, or run `cnblogs user login`."
        ))
    }
}

fn write_status_authenticated(
    ctx: &mut Context,
    source: TokenSource,
    user: &UserInfo,
) -> Result<()> {
    if ctx.json {
        #[derive(Serialize)]
        struct StatusBody<'a> {
            authenticated: bool,
            token_source: TokenSource,
            #[serde(flatten)]
            user: &'a UserInfo,
        }
        ctx.terminal.write_json(&StatusBody {
            authenticated: true,
            token_source: source,
            user,
        })
    } else {
        ctx.terminal.writeln(format!(
            "logged in (token_source={})",
            source.as_str().bright_cyan()
        ))?;
        ctx.terminal.writeln(user.format_user_info())
    }
}

fn handle_logout(ctx: &mut Context, dry_run: bool) -> Result<()> {
    if dry_run {
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "DELETE",
            CREDENTIAL_TARGET,
            json!({}),
            &[],
        );
    }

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
        ctx.terminal.writeln(format!(
            "Cleared ~/.cnblogs/token (environment variables {ENV_OPENAPI_TOKEN} and {ENV_BLOG_APP} are unchanged)."
        ))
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
            "{} followers, page {}, page size {}",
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
            "Following {} users, page {}, page size {}",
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
    use crate::shared::write_guard::DryRunReport;

    #[test]
    fn status_refresh_preserves_openapi_token() {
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
        };
        cache.apply_user_info(&user);

        assert_eq!(cache.token, "file-pat");
        assert_eq!(cache.id, 42);
        assert_eq!(cache.blog_app, "ada");
        assert_eq!(cache.username, "Ada");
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
    }

    #[test]
    fn login_dry_run_report_redacts_token() {
        let secret = "login-secret-pat";
        let report = DryRunReport::new(
            "PUT",
            CREDENTIAL_TARGET,
            json!({ "token": secret }),
            &[secret],
        );
        assert!(report.dry_run);
        assert_eq!(report.method, "PUT");
        assert_eq!(report.target, CREDENTIAL_TARGET);
        assert_eq!(report.body["token"], "***");
        let encoded = serde_json::to_string(&report).unwrap();
        assert!(!encoded.contains(secret));
    }

    #[test]
    fn logout_dry_run_report_has_no_secret_fields() {
        let report = DryRunReport::new("DELETE", CREDENTIAL_TARGET, json!({}), &[]);
        assert!(report.dry_run);
        assert_eq!(report.method, "DELETE");
        assert_eq!(report.target, CREDENTIAL_TARGET);
        assert_eq!(report.body, json!({}));
    }
}
