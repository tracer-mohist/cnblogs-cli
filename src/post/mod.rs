pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod frontmatter;
pub(crate) mod model;
pub(crate) mod write;

use owo_colors::OwoColorize;

use crate::shared::config::{require_blog_app, require_metaweblog_token};
use crate::shared::context::Context;
use crate::shared::error::{Error, Result};
use crate::shared::json_out::{DeletedBody, IdBody};
use crate::shared::metaweblog::MetaWeblogClient;
use crate::shared::write_guard::{emit_dry_run, require_yes};

use self::command::{
    CreateArgs, DeleteArgs, ListArgs, PostAction, PostCommand, ReplayArgs, ShowArgs, UpdateArgs,
};
use self::model::PostShowJson;
use self::write::{
    WritePostJson, delete_post_params, dry_run_body_for_delete, dry_run_body_for_write,
    edit_post_params, load_markdown_file, new_post_params, parse_new_post_id, prepare_post,
};

pub(crate) async fn endpoint(cmd: PostCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        PostAction::Create(arg) => handle_create(arg, ctx).await,
        PostAction::Update(arg) => handle_update(arg, ctx).await,
        PostAction::Delete(arg) => handle_delete(arg, ctx).await,
        PostAction::List(arg) => handle_list(arg, ctx).await,
        PostAction::Replay(arg) => handle_replay(arg, ctx).await,
        PostAction::Show(arg) => handle_show(arg, ctx).await,
    }
}

async fn handle_create(arg: CreateArgs, ctx: &mut Context) -> Result<()> {
    let source = load_markdown_file(&arg.file)?;
    let prepared = prepare_post(&source, &arg.flags)?;
    let blog_app = require_blog_app(&ctx.cache)?;
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = blog_app.clone();
    let target = MetaWeblogClient::endpoint(&blog_app);
    let params = new_post_params(&username, &password, &prepared);

    if arg.flags.dry_run {
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "metaWeblog.newPost",
            &target,
            dry_run_body_for_write(&username, &password, &prepared),
            &[&password],
        );
    }

    let value = MetaWeblogClient::new(&ctx.client)
        .call(&blog_app, "metaWeblog.newPost", &params, None)
        .await?;
    let id = parse_new_post_id(&value)?;
    write_post_success(ctx, id, prepared.publish)
}

async fn handle_update(arg: UpdateArgs, ctx: &mut Context) -> Result<()> {
    let source = load_markdown_file(&arg.file)?;
    let prepared = prepare_post(&source, &arg.flags)?;
    let blog_app = require_blog_app(&ctx.cache)?;
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = blog_app.clone();
    let target = MetaWeblogClient::endpoint(&blog_app);
    let params = edit_post_params(arg.id, &username, &password, &prepared);

    if arg.flags.dry_run {
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "metaWeblog.editPost",
            &target,
            dry_run_body_for_write(&username, &password, &prepared),
            &[&password],
        );
    }

    MetaWeblogClient::new(&ctx.client)
        .call(&blog_app, "metaWeblog.editPost", &params, None)
        .await?;
    write_post_success(ctx, arg.id, prepared.publish)
}

async fn handle_delete(arg: DeleteArgs, ctx: &mut Context) -> Result<()> {
    require_yes(arg.yes)?;
    let blog_app = require_blog_app(&ctx.cache)?;
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = blog_app.clone();
    let target = MetaWeblogClient::endpoint(&blog_app);
    let params = delete_post_params(arg.id, &username, &password);

    if arg.dry_run {
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "blogger.deletePost",
            &target,
            dry_run_body_for_delete(arg.id, &username, &password),
            &[&password],
        );
    }

    MetaWeblogClient::new(&ctx.client)
        .call(&blog_app, "blogger.deletePost", &params, None)
        .await?;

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
    // Human mode: plain Markdown on stdout (no termimad).
    ctx.terminal.write(&md)?;
    if !md.ends_with('\n') {
        ctx.terminal.writeln("")?;
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::config::Cache;
    use crate::shared::http::ApiClient;
    use crate::shared::metaweblog::RpcValue;
    use crate::shared::write_guard::DryRunReport;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_xml_server(body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = [0_u8; 8192];
            let mut total = Vec::new();
            loop {
                if total.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
                let n = match stream.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                total.extend_from_slice(&buf[..n]);
            }
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            drop(stream.write_all(response.as_bytes()).await);
            drop(stream.shutdown().await);
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn mock_new_post_returns_id() {
        let base = spawn_xml_server(
            r#"<?xml version="1.0"?><methodResponse><params><param><value><string>99</string></value></param></params></methodResponse>"#,
        )
        .await;
        let client = ApiClient::builder()
            .https_only(false)
            .request_timeout(Duration::from_secs(2))
            .connect_timeout(Duration::from_secs(2))
            .build()
            .unwrap();
        let prepared = write::PreparedPost {
            title: "t".into(),
            body: "b".into(),
            categories: vec![],
            tags: vec![],
            publish: false,
        };
        let params = new_post_params("ada", "secret", &prepared);
        let value = MetaWeblogClient::new(&client)
            .call_url(
                &format!("{base}/metaweblog/ada"),
                "metaWeblog.newPost",
                &params,
                None,
            )
            .await
            .unwrap();
        assert_eq!(parse_new_post_id(&value).unwrap(), 99);
        assert!(matches!(params.get(2), Some(RpcValue::String(p)) if p == "secret"));
    }

    #[test]
    fn dry_run_body_redacts_password() {
        let prepared = write::PreparedPost {
            title: "t".into(),
            body: "body".into(),
            categories: vec!["c".into()],
            tags: vec!["tag".into()],
            publish: false,
        };
        let body = dry_run_body_for_write("ada", "mw-secret", &prepared);
        let report = DryRunReport::new(
            "metaWeblog.newPost",
            "https://rpc.cnblogs.com/metaweblog/ada",
            body,
            &["mw-secret"],
        );
        assert_eq!(report.body["password"], "***");
        let encoded = serde_json::to_string(&report).unwrap();
        assert!(!encoded.contains("mw-secret"));
    }

    #[test]
    fn delete_requires_yes_helper() {
        let err = require_yes(false).unwrap_err();
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn cache_helpers_used_for_credentials() {
        let cache = Cache {
            blog_app: "ada".into(),
            metaweblog_token: "tok".into(),
            ..Cache::default()
        };
        assert_eq!(require_blog_app(&cache).unwrap(), "ada");
        assert_eq!(require_metaweblog_token(&cache).unwrap(), "tok");
    }
}
