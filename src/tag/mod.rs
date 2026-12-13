pub(crate) mod command;
pub(crate) mod model;

use crate::shared::config::require_openapi_token;
use crate::shared::context::Context;
use crate::shared::error::Result;
use crate::shared::urls;

use self::command::{TagAction, TagCommand};
use self::model::parse_tag_list;

pub(crate) async fn endpoint(cmd: TagCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        TagAction::List => handle_list(ctx).await,
    }
}

async fn handle_list(ctx: &mut Context) -> Result<()> {
    require_openapi_token(&ctx.cache)?;
    let text = ctx.client.get(urls::write_url("tags/list")).text().await?;
    let tags = parse_tag_list(&text)?;
    if ctx.json {
        return ctx.terminal.write_json(&tags);
    }
    if tags.is_empty() {
        ctx.terminal.writeln("(no tags)")?;
        return Ok(());
    }
    for tag in tags {
        ctx.terminal
            .writeln(format!("{} ({}) use={}", tag.name, tag.id, tag.use_count))?;
    }
    Ok(())
}
