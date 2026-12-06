pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod model;

use crate::shared::context::Context;
use crate::shared::error::Result;

use self::command::{ListArgs, NewsAction, NewsCommand};

pub(crate) async fn endpoint(cmd: NewsCommand, ctx: &mut Context) -> Result<()> {
    match cmd.commands {
        NewsAction::List(arg) => handle_list(arg, ctx).await,
    }
}

async fn handle_list(arg: ListArgs, ctx: &mut Context) -> Result<()> {
    let items = api::list_news(&ctx.client, arg).await?;
    if ctx.json {
        return ctx.terminal.write_json(&items);
    }
    for x in items {
        ctx.terminal.writeln(x.into_format()?)?;
    }
    Ok(())
}
