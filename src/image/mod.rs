pub(crate) mod command;
pub(crate) mod mime;
pub(crate) mod upload;

use crate::shared::config::{
    require_blog_app, require_metaweblog_token, resolve_metaweblog_username,
};
use crate::shared::context::Context;
use crate::shared::error::Result;
use crate::shared::metaweblog::MetaWeblogClient;
use crate::shared::write_guard::emit_dry_run;

use self::command::{ImageAction, ImageCommand, UploadArgs};
use self::upload::{
    UPLOAD_TIMEOUT, UploadJson, dry_run_body_for_upload, new_media_params, parse_media_url,
    prepare_upload_meta, read_image_bytes,
};

pub(crate) async fn endpoint(cmd: ImageCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        ImageAction::Upload(arg) => handle_upload(arg, ctx).await,
    }
}

async fn handle_upload(arg: UploadArgs, ctx: &mut Context) -> Result<()> {
    let prepared = prepare_upload_meta(&arg.path)?;
    let blog_app = require_blog_app(&ctx.cache)?;
    let password = require_metaweblog_token(&ctx.cache)?;
    let username = resolve_metaweblog_username(&ctx.cache, &blog_app);
    let target = MetaWeblogClient::endpoint(&blog_app);

    if arg.dry_run {
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "metaWeblog.newMediaObject",
            &target,
            dry_run_body_for_upload(&username, &password, &prepared),
            &[&password],
        );
    }

    let bits = read_image_bytes(&arg.path)?;
    let params = new_media_params(&username, &password, &prepared, bits);
    let value = MetaWeblogClient::new(&ctx.client)
        .call(
            &blog_app,
            "metaWeblog.newMediaObject",
            &params,
            Some(UPLOAD_TIMEOUT),
        )
        .await?;
    let url = parse_media_url(&value)?;

    if ctx.json {
        ctx.terminal.write_json(&UploadJson { url })
    } else {
        ctx.terminal.writeln(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::error::Error;
    use crate::shared::http::ApiClient;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_slow_xml_server(hold: Duration, body: &'static str) -> String {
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
            tokio::time::sleep(hold).await;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            drop(stream.write_all(response.as_bytes()).await);
            drop(stream.shutdown().await);
        });
        format!("http://{addr}")
    }

    async fn spawn_xml_server(body: &'static str) -> String {
        spawn_slow_xml_server(Duration::from_millis(0), body).await
    }

    fn test_client() -> ApiClient {
        ApiClient::builder()
            .https_only(false)
            .request_timeout(Duration::from_secs(5))
            .connect_timeout(Duration::from_secs(2))
            .build()
            .unwrap()
    }

    #[test]
    fn production_upload_timeout_constant() {
        assert_eq!(UPLOAD_TIMEOUT.as_secs(), 120);
    }

    #[tokio::test]
    async fn injectable_short_timeout_trips_on_slow_server() {
        // Prove MetaWeblogClient honors per-call timeout (same path as upload's 120s).
        let base = spawn_slow_xml_server(
            Duration::from_secs(2),
            r#"<?xml version="1.0"?><methodResponse><params><param><value><struct><member><name>url</name><value><string>https://img/x</string></value></member></struct></value></param></params></methodResponse>"#,
        )
        .await;
        let client = test_client();
        let prepared = upload::PreparedUpload {
            name: "x.png".into(),
            mime: "image/png",
            size: 2,
        };
        let params = new_media_params("ada", "secret", &prepared, b"hi".to_vec());
        let err = MetaWeblogClient::new(&client)
            .call_url(
                &format!("{base}/metaweblog/ada"),
                "metaWeblog.newMediaObject",
                &params,
                Some(Duration::from_millis(50)),
            )
            .await
            .unwrap_err();
        assert!(
            matches!(err, Error::Api { status: None, .. }),
            "expected timeout Api without status, got {err:?}"
        );
    }

    #[tokio::test]
    async fn mock_new_media_object_returns_url() {
        let body = r#"<?xml version="1.0"?><methodResponse><params><param><value><struct><member><name>url</name><value><string>https://img2024.cnblogs.com/blog/1/x.png</string></value></member></struct></value></param></params></methodResponse>"#;
        let base = spawn_xml_server(body).await;
        let client = test_client();
        let prepared = upload::PreparedUpload {
            name: "x.png".into(),
            mime: "image/png",
            size: 2,
        };
        let params = new_media_params("ada", "secret", &prepared, b"hi".to_vec());
        let value = MetaWeblogClient::new(&client)
            .call_url(
                &format!("{base}/metaweblog/ada"),
                "metaWeblog.newMediaObject",
                &params,
                Some(UPLOAD_TIMEOUT),
            )
            .await
            .unwrap();
        assert_eq!(
            parse_media_url(&value).unwrap(),
            "https://img2024.cnblogs.com/blog/1/x.png"
        );
    }
}
