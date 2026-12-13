pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod frontmatter;
pub(crate) mod model;
pub(crate) mod parse;
pub(crate) mod write;

use owo_colors::OwoColorize;

use crate::shared::config::{
    require_blog_app, require_metaweblog_token, resolve_metaweblog_username,
};
use crate::shared::context::Context;
use crate::shared::error::{Error, Result};
use crate::shared::json_out::DeletedBody;
use crate::shared::metaweblog::MetaWeblogClient;
use crate::shared::write_guard::{emit_dry_run, require_yes};

use self::command::{
    CommentAction, CommentCommand, CommentCreateArgs, CommentListArgs, CreateArgs, DeleteArgs,
    ListArgs, PostAction, PostCommand, ReplayArgs, ShowArgs, UpdateArgs,
};
use self::model::{CommentCreatedFlag, CommentCreatedId, PostShowJson};
use self::parse::{get_recent_posts_params, parse_post_full, parse_recent_posts};
use self::write::{
    PublishDecision, WritePostJson, delete_post_params, dry_run_body_for_delete,
    dry_run_body_for_write, edit_post_params, get_post_params, load_markdown_file, new_post_params,
    parse_new_post_id, parse_publish_from_get_post, prepare_post_for_create,
    prepare_post_for_update, publish_status_unknown_usage,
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
    let prepared = prepare_post_for_create(&source, &arg.flags)?;
    let blog_app = require_blog_app(&ctx.cache)?;
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = resolve_metaweblog_username(&ctx.cache, &blog_app);
    let target = MetaWeblogClient::endpoint(&blog_app);
    let params = new_post_params(&username, &password, &prepared)?;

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
    let published = match prepared.publish {
        PublishDecision::Set(b) => b,
        PublishDecision::KeepExisting => false,
    };
    write_post_success(ctx, id, published)
}

async fn handle_update(arg: UpdateArgs, ctx: &mut Context) -> Result<()> {
    let source = load_markdown_file(&arg.file)?;
    let mut prepared = prepare_post_for_update(&source, &arg.flags)?;
    let blog_app = require_blog_app(&ctx.cache)?;
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = resolve_metaweblog_username(&ctx.cache, &blog_app);
    let target = MetaWeblogClient::endpoint(&blog_app);

    // Dry-run never calls getPost; KeepExisting → publish: "unchanged".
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

    if prepared.publish == PublishDecision::KeepExisting {
        let current = MetaWeblogClient::new(&ctx.client)
            .call(
                &blog_app,
                "metaWeblog.getPost",
                &get_post_params(arg.id, &username, &password),
                None,
            )
            .await?;
        let publish =
            parse_publish_from_get_post(&current).ok_or_else(publish_status_unknown_usage)?;
        prepared.publish = PublishDecision::Set(publish);
    }

    let published = match prepared.publish {
        PublishDecision::Set(b) => b,
        PublishDecision::KeepExisting => {
            return Err(Error::Usage(
                "internal error: publish decision not resolved before editPost".into(),
            ));
        }
    };
    let params = edit_post_params(arg.id, &username, &password, &prepared)?;
    MetaWeblogClient::new(&ctx.client)
        .call(&blog_app, "metaWeblog.editPost", &params, None)
        .await?;
    write_post_success(ctx, arg.id, published)
}

async fn handle_delete(arg: DeleteArgs, ctx: &mut Context) -> Result<()> {
    // `--dry-run` is checked before `--yes`, matching `ing delete`.
    if !arg.dry_run {
        require_yes(arg.yes)?;
    }
    let blog_app = require_blog_app(&ctx.cache)?;
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = resolve_metaweblog_username(&ctx.cache, &blog_app);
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
    if arg.include_drafts {
        return handle_list_include_drafts(arg, ctx).await;
    }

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

async fn handle_list_include_drafts(arg: ListArgs, ctx: &mut Context) -> Result<()> {
    let blog_app = match &arg.name {
        Some(n) => n.clone(),
        None => require_blog_app(&ctx.cache)?,
    };
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = resolve_metaweblog_username(&ctx.cache, &blog_app);
    let params = get_recent_posts_params(&username, &password, arg.page_size);
    let value = MetaWeblogClient::new(&ctx.client)
        .call(&blog_app, "metaWeblog.getRecentPosts", &params, None)
        .await?;
    let posts = parse_recent_posts(&value)?;
    if ctx.json {
        return ctx.terminal.write_json(&posts);
    }
    if posts.is_empty() {
        ctx.terminal.writeln("(no posts)")?;
        return Ok(());
    }
    for post in posts {
        ctx.terminal.writeln(post.into_format())?;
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
        Some(n) => n.clone(),
        None => require_blog_app(&ctx.cache)?,
    };
    let comments = api::list_comments(&ctx.client, &blog_app, arg.id, &arg).await?;
    if ctx.json {
        // OpenAPI returns a bare array (no total_count) → JSON array, not Page.
        return ctx.terminal.write_json(&comments);
    }
    if comments.is_empty() {
        ctx.terminal.writeln("(no comments)")?;
        return Ok(());
    }
    for c in comments {
        ctx.terminal.writeln(c.into_format())?;
    }
    Ok(())
}

async fn handle_comment_create(arg: CommentCreateArgs, ctx: &mut Context) -> Result<()> {
    let blog_app = match &arg.name {
        Some(n) => n.clone(),
        None => require_blog_app(&ctx.cache)?,
    };
    let target = api::comments_url(&blog_app, arg.id);
    let body_json = serde_json::json!({ "body": arg.body });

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
    let blog_app = match &arg.name {
        Some(n) => n.clone(),
        None => require_blog_app(&ctx.cache)?,
    };
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = resolve_metaweblog_username(&ctx.cache, &blog_app);
    let value = MetaWeblogClient::new(&ctx.client)
        .call(
            &blog_app,
            "metaWeblog.getPost",
            &get_post_params(arg.id, &username, &password),
            None,
        )
        .await?;
    let post = parse_post_full(&value)?;
    if ctx.json {
        return ctx.terminal.write_json(&post);
    }
    ctx.terminal.write(post.into_human())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::config::Cache;
    use crate::shared::http::ApiClient;
    use crate::shared::metaweblog::RpcValue;
    use crate::shared::write_guard::DryRunReport;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_xml_server(body: &'static str) -> String {
        spawn_xml_server_seq(vec![body]).await
    }

    async fn spawn_xml_server_seq(bodies: Vec<&'static str>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let queue = Arc::new(Mutex::new(bodies));
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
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
                let body = {
                    let mut q = queue.lock().unwrap();
                    if q.is_empty() {
                        break;
                    }
                    q.remove(0)
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                drop(stream.write_all(response.as_bytes()).await);
                drop(stream.shutdown().await);
            }
        });
        format!("http://{addr}")
    }

    fn test_client() -> ApiClient {
        ApiClient::builder()
            .https_only(false)
            .request_timeout(Duration::from_secs(2))
            .connect_timeout(Duration::from_secs(2))
            .build()
            .unwrap()
    }

    #[tokio::test]
    async fn mock_new_post_returns_id() {
        let base = spawn_xml_server(
            r#"<?xml version="1.0"?><methodResponse><params><param><value><string>99</string></value></param></params></methodResponse>"#,
        )
        .await;
        let client = test_client();
        let prepared = write::PreparedPost {
            title: "t".into(),
            body: "b".into(),
            categories: vec![],
            tags: vec![],
            publish: PublishDecision::Set(false),
        };
        let params = new_post_params("ada", "secret", &prepared).unwrap();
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
        assert!(matches!(params.get(4), Some(RpcValue::Boolean(false))));
    }

    #[tokio::test]
    async fn mock_get_recent_posts_includes_draft() {
        let body = r#"<?xml version="1.0"?><methodResponse><params><param><value><array><data>
<value><struct>
<member><name>postid</name><value><string>42</string></value></member>
<member><name>title</name><value><string>Draft note</string></value></member>
<member><name>description</name><value><string># Draft</string></value></member>
<member><name>categories</name><value><array><data>
<value><string>[Markdown]</string></value>
<value><string>Rust</string></value>
</data></array></value></member>
<member><name>mt_keywords</name><value><string>cli</string></value></member>
<member><name>dateCreated</name><value><dateTime.iso8601>20260102T03:04:05</dateTime.iso8601></value></member>
<member><name>link</name><value><string>https://www.cnblogs.com/ada/p/42</string></value></member>
<member><name>post_status</name><value><string>draft</string></value></member>
</struct></value>
</data></array></value></param></params></methodResponse>"#;
        let base = spawn_xml_server(body).await;
        let client = test_client();
        let params = get_recent_posts_params("ada", "secret", 10);
        let value = MetaWeblogClient::new(&client)
            .call_url(
                &format!("{base}/metaweblog/ada"),
                "metaWeblog.getRecentPosts",
                &params,
                None,
            )
            .await
            .unwrap();
        let posts = parse_recent_posts(&value).unwrap();
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0].id, 42);
        assert!(!posts[0].published);
        assert_eq!(posts[0].categories, vec!["Rust".to_owned()]);
    }

    #[tokio::test]
    async fn mock_get_post_full_markdown() {
        let body = r#"<?xml version="1.0"?><methodResponse><params><param><value><struct>
<member><name>postid</name><value><string>7</string></value></member>
<member><name>title</name><value><string>Full</string></value></member>
<member><name>description</name><value><string># Full

Body</string></value></member>
<member><name>categories</name><value><array><data>
<value><string>[Markdown]</string></value>
</data></array></value></member>
<member><name>post_status</name><value><string>draft</string></value></member>
</struct></value></param></params></methodResponse>"#;
        let base = spawn_xml_server(body).await;
        let client = test_client();
        let params = get_post_params(7, "ada", "secret");
        let value = MetaWeblogClient::new(&client)
            .call_url(
                &format!("{base}/metaweblog/ada"),
                "metaWeblog.getPost",
                &params,
                None,
            )
            .await
            .unwrap();
        let post = parse_post_full(&value).unwrap();
        assert_eq!(post.id, 7);
        assert!(!post.published);
        assert_eq!(post.markdown, "# Full\n\nBody");
    }

    #[tokio::test]
    async fn update_without_flag_keeps_published_via_get_post() {
        // getPost reports published; editPost must receive publish=true.
        let get_post = r#"<?xml version="1.0"?><methodResponse><params><param><value><struct><member><name>title</name><value><string>t</string></value></member><member><name>post_status</name><value><string>publish</string></value></member></struct></value></param></params></methodResponse>"#;
        let edit_ok = r#"<?xml version="1.0"?><methodResponse><params><param><value><boolean>1</boolean></value></param></params></methodResponse>"#;
        let base = spawn_xml_server_seq(vec![get_post, edit_ok]).await;
        let client = test_client();
        let mw = MetaWeblogClient::new(&client);
        let url = format!("{base}/metaweblog/ada");

        let current = mw
            .call_url(
                &url,
                "metaWeblog.getPost",
                &get_post_params(42, "ada", "secret"),
                None,
            )
            .await
            .unwrap();
        let publish = parse_publish_from_get_post(&current).expect("post_status");
        assert!(publish);

        let prepared = write::PreparedPost {
            title: "t".into(),
            body: "b".into(),
            categories: vec![],
            tags: vec![],
            publish: PublishDecision::Set(publish),
        };
        let params = edit_post_params(42, "ada", "secret", &prepared).unwrap();
        assert!(matches!(params.get(4), Some(RpcValue::Boolean(true))));
        mw.call_url(&url, "metaWeblog.editPost", &params, None)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn update_with_draft_flag_unpublishes() {
        let edit_ok = r#"<?xml version="1.0"?><methodResponse><params><param><value><boolean>1</boolean></value></param></params></methodResponse>"#;
        let base = spawn_xml_server(edit_ok).await;
        let client = test_client();
        let prepared = write::PreparedPost {
            title: "t".into(),
            body: "b".into(),
            categories: vec![],
            tags: vec![],
            publish: PublishDecision::Set(false),
        };
        let params = edit_post_params(7, "ada", "secret", &prepared).unwrap();
        assert!(matches!(params.get(4), Some(RpcValue::Boolean(false))));
        MetaWeblogClient::new(&client)
            .call_url(
                &format!("{base}/metaweblog/ada"),
                "metaWeblog.editPost",
                &params,
                None,
            )
            .await
            .unwrap();
    }

    #[test]
    fn get_post_without_status_is_usage() {
        let value = RpcValue::Struct(vec![("title".into(), RpcValue::String("t".into()))]);
        assert!(parse_publish_from_get_post(&value).is_none());
        let err = publish_status_unknown_usage();
        assert_eq!(err.exit_code(), 2);
        assert!(err.to_string().contains("--draft") || err.to_string().contains("--publish"));
    }

    #[test]
    fn dry_run_body_redacts_password() {
        let prepared = write::PreparedPost {
            title: "t".into(),
            body: "body".into(),
            categories: vec!["c".into()],
            tags: vec!["tag".into()],
            publish: PublishDecision::Set(false),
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
    fn dry_run_update_unchanged_publish() {
        let prepared = write::PreparedPost {
            title: "t".into(),
            body: "body".into(),
            categories: vec![],
            tags: vec![],
            publish: PublishDecision::KeepExisting,
        };
        let body = dry_run_body_for_write("ada", "mw-secret", &prepared);
        assert_eq!(body["publish"], "unchanged");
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

    async fn spawn_json_server(body: &'static str) -> String {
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
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            drop(stream.write_all(response.as_bytes()).await);
            drop(stream.shutdown().await);
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn mock_openapi_list_comments() {
        let body = r#"[{"Id":9,"Body":"hi","Author":"Ada","AuthorUrl":"u","FaceUrl":"f","Floor":1,"DateAdded":"2026-01-02T03:04:05"}]"#;
        let base = spawn_json_server(body).await;
        let client = test_client();
        let query = CommentListArgs {
            id: 1,
            name: None,
            page_index: 1,
            page_size: 20,
        };
        let comments: Vec<model::PostComment> = client
            .get(format!("{base}/blogs/ada/posts/1/comments"))
            .query(&query)
            .json_body()
            .await
            .unwrap();
        assert_eq!(comments.len(), 1);
        assert_eq!(comments[0].id, 9);
        assert_eq!(comments[0].body, "hi");
    }

    #[tokio::test]
    async fn mock_openapi_create_comment_with_id() {
        let base = spawn_json_server(r#"{"Id":42}"#).await;
        let client = test_client();
        let text = client
            .post(format!("{base}/blogs/ada/posts/1/comments"))
            .json(&model::CreateCommentBody {
                body: "hello".into(),
            })
            .text()
            .await
            .unwrap();
        assert_eq!(api::parse_created_comment_id(&text), Some(42));
    }

    #[tokio::test]
    async fn mock_openapi_create_comment_empty_body() {
        let base = spawn_json_server("").await;
        let client = test_client();
        let text = client
            .post(format!("{base}/blogs/ada/posts/1/comments"))
            .json(&model::CreateCommentBody {
                body: "hello".into(),
            })
            .text()
            .await
            .unwrap();
        assert!(api::parse_created_comment_id(&text).is_none());
    }

    #[test]
    fn parse_created_comment_id_variants() {
        assert_eq!(api::parse_created_comment_id(""), None);
        assert_eq!(api::parse_created_comment_id("99"), Some(99));
        assert_eq!(api::parse_created_comment_id(r#"{"id":7}"#), Some(7));
        assert_eq!(api::parse_created_comment_id(r#"{"Id":8}"#), Some(8));
        assert_eq!(api::parse_created_comment_id(r#"{"ok":true}"#), None);
    }

    #[test]
    fn comment_create_dry_run_body() {
        let report = DryRunReport::new(
            "POST",
            "https://api.cnblogs.com/api/blogs/ada/posts/1/comments",
            serde_json::json!({ "body": "hello" }),
            &[],
        );
        assert!(report.dry_run);
        assert_eq!(report.method, "POST");
        assert_eq!(report.body["body"], "hello");
    }
}
