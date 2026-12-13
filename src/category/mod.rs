pub(crate) mod command;
pub(crate) mod model;
pub(crate) mod parse;

use owo_colors::OwoColorize;

use crate::shared::config::{
    require_blog_app, require_metaweblog_token, resolve_metaweblog_username,
};
use crate::shared::context::Context;
use crate::shared::error::Result;
use crate::shared::metaweblog::MetaWeblogClient;
use crate::shared::write_guard::emit_dry_run;

use self::command::{CategoryAction, CategoryCommand, CreateArgs, ListArgs};
use self::model::CreateCategoryJson;
use self::parse::{
    dry_run_body_for_create, get_categories_params, new_category_params, parse_categories,
    parse_new_category_id,
};

pub(crate) async fn endpoint(cmd: CategoryCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        CategoryAction::List(arg) => handle_list(arg, ctx).await,
        CategoryAction::Create(arg) => handle_create(arg, ctx).await,
    }
}

async fn handle_list(_arg: ListArgs, ctx: &mut Context) -> Result<()> {
    let blog_app = require_blog_app(&ctx.cache)?;
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = resolve_metaweblog_username(&ctx.cache, &blog_app);
    let params = get_categories_params(&username, &password);

    let value = MetaWeblogClient::new(&ctx.client)
        .call(&blog_app, "metaWeblog.getCategories", &params, None)
        .await?;
    let categories = parse_categories(&value)?;

    if ctx.json {
        return ctx.terminal.write_json(&categories);
    }
    if categories.is_empty() {
        ctx.terminal.writeln("(no categories)")?;
        return Ok(());
    }
    for cat in categories {
        let title = cat.title;
        let mut line = if let Some(id) = cat.id {
            format!("{title} ({id})")
        } else {
            title.clone()
        };
        if let Some(desc) = cat.description
            && !desc.is_empty()
            && desc != title
        {
            line = format!("{line} — {desc}");
        }
        ctx.terminal.writeln(line)?;
    }
    Ok(())
}

async fn handle_create(arg: CreateArgs, ctx: &mut Context) -> Result<()> {
    let blog_app = require_blog_app(&ctx.cache)?;
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = resolve_metaweblog_username(&ctx.cache, &blog_app);
    let target = MetaWeblogClient::endpoint(&blog_app);
    let params = new_category_params(&username, &password, &arg.name);

    if arg.dry_run {
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "wp.newCategory",
            &target,
            dry_run_body_for_create(&username, &password, &arg.name),
            &[&password],
        );
    }

    let value = MetaWeblogClient::new(&ctx.client)
        .call(&blog_app, "wp.newCategory", &params, None)
        .await?;
    let id = parse_new_category_id(&value)?;

    if ctx.json {
        ctx.terminal.write_json(&CreateCategoryJson {
            id,
            title: arg.name,
        })
    } else {
        ctx.terminal.writeln(format!(
            "category {title} ({id})",
            title = arg.name.bright_green(),
            id = id.to_string().bright_cyan()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn test_client() -> ApiClient {
        ApiClient::builder()
            .https_only(false)
            .request_timeout(Duration::from_secs(2))
            .connect_timeout(Duration::from_secs(2))
            .build()
            .unwrap()
    }

    #[tokio::test]
    async fn mock_get_categories_filters_markdown() {
        let body = r#"<?xml version="1.0"?><methodResponse><params><param><value><array><data><value><struct><member><name>title</name><value><string>[Markdown]</string></value></member><member><name>categoryid</name><value><string>-5</string></value></member><member><name>description</name><value><string>[Markdown]</string></value></member></struct></value><value><struct><member><name>title</name><value><string>Rust</string></value></member><member><name>categoryid</name><value><string>7</string></value></member><member><name>description</name><value><string>rust posts</string></value></member></struct></value></data></array></value></param></params></methodResponse>"#;
        let base = spawn_xml_server(body).await;
        let client = test_client();
        let params = get_categories_params("ada", "secret");
        let value = MetaWeblogClient::new(&client)
            .call_url(
                &format!("{base}/metaweblog/ada"),
                "metaWeblog.getCategories",
                &params,
                None,
            )
            .await
            .unwrap();
        let list = parse_categories(&value).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "Rust");
        assert_eq!(list[0].id, Some(7));
        assert_eq!(list[0].description.as_deref(), Some("rust posts"));
    }

    #[tokio::test]
    async fn mock_new_category_returns_id() {
        let body = r#"<?xml version="1.0"?><methodResponse><params><param><value><i4>1536823</i4></value></param></params></methodResponse>"#;
        let base = spawn_xml_server(body).await;
        let client = test_client();
        let params = new_category_params("ada", "secret", "Rust");
        assert!(matches!(
            params.get(3),
            Some(RpcValue::Struct(members)) if members.iter().any(|(k, v)| {
                k == "name" && matches!(v, RpcValue::String(s) if s == "Rust")
            })
        ));
        let value = MetaWeblogClient::new(&client)
            .call_url(
                &format!("{base}/metaweblog/ada"),
                "wp.newCategory",
                &params,
                None,
            )
            .await
            .unwrap();
        assert_eq!(parse_new_category_id(&value).unwrap(), 1_536_823);
    }

    #[test]
    fn dry_run_create_redacts_password() {
        let body = dry_run_body_for_create("ada", "mw-secret", "Rust");
        let report = DryRunReport::new(
            "wp.newCategory",
            "https://rpc.cnblogs.com/metaweblog/ada",
            body,
            &["mw-secret"],
        );
        assert_eq!(report.body["password"], "***");
        assert_eq!(report.body["category"]["name"], "Rust");
        let encoded = serde_json::to_string(&report).unwrap();
        assert!(!encoded.contains("mw-secret"));
    }
}
