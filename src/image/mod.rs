pub(crate) mod command;
pub(crate) mod mime;
pub(crate) mod upload;

use crate::shared::config::require_openapi_token;
use crate::shared::context::Context;
use crate::shared::error::Result;
use crate::shared::urls;
use crate::shared::write_guard::emit_dry_run;

use self::command::{ImageAction, ImageCommand, UploadArgs};
use self::upload::{
    UPLOAD_TIMEOUT, UploadJson, dry_run_body, multipart_form, parse_upload_url,
    prepare_upload_meta, read_image_bytes,
};

pub(crate) async fn endpoint(cmd: ImageCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        ImageAction::Upload(arg) => handle_upload(arg, ctx).await,
    }
}

async fn handle_upload(arg: UploadArgs, ctx: &mut Context) -> Result<()> {
    let prepared = prepare_upload_meta(&arg.path)?;
    let target = urls::write_url("posts/body/images");
    if arg.dry_run {
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "POST",
            &target,
            dry_run_body(&prepared),
            &[],
        );
    }
    require_openapi_token(&ctx.cache)?;
    let bytes = read_image_bytes(&arg.path)?;
    let form = multipart_form(&prepared, bytes)?;
    let text = ctx
        .client
        .post(&target)
        .multipart(form)
        .timeout(UPLOAD_TIMEOUT)
        .text()
        .await?;
    let url = parse_upload_url(&text)?;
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

    #[test]
    fn production_upload_timeout_constant() {
        assert_eq!(UPLOAD_TIMEOUT.as_secs(), 120);
    }

    #[tokio::test]
    async fn short_timeout_is_io_error() {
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
            tokio::time::sleep(Duration::from_secs(2)).await;
            drop(stream.shutdown().await);
        });
        let client = ApiClient::builder()
            .https_only(false)
            .token(Some("pat"))
            .request_timeout(Duration::from_secs(5))
            .connect_timeout(Duration::from_secs(2))
            .build()
            .unwrap();
        let form = multipart_form(
            &upload::PreparedUpload {
                name: "x.png".into(),
                mime: "image/png",
                size: 2,
            },
            b"hi".to_vec(),
        )
        .unwrap();
        let err = client
            .post(format!("http://{addr}/posts/body/images"))
            .multipart(form)
            .timeout(Duration::from_millis(50))
            .text()
            .await
            .unwrap_err();
        assert!(
            matches!(err, Error::Io(_)),
            "expected Io timeout, got {err:?}"
        );
        assert_eq!(err.exit_code(), 6);
    }
}
