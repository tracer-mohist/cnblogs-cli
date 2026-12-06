//!
//! 闪存相关逻辑
//!

pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod format;
pub(crate) mod model;
pub(crate) mod strings;

use owo_colors::OwoColorize;

use crate::shared::context::Context;
use crate::shared::error::Result;
use crate::shared::json_out::{DeletedBody, DeletedCommentBody, IdBody};

use self::command::{
    IngAction, IngContent, IngDelete, IngListArg, IngReplayContent, IngShowDetail,
};

pub(crate) async fn endpoint(cmd: IngAction, ctx: &mut Context) -> Result<()> {
    match cmd {
        IngAction::List(action) => handle_list_action(action, ctx).await,
        IngAction::Create(action) => handle_create_action(action, ctx).await,
        IngAction::Delete(action) => handle_delete_action(action, ctx).await,
        IngAction::Replay(action) => handle_replay_action(action, ctx).await,
        IngAction::Show(action) => handle_show_action(action, ctx).await,
    }
}

/// 查看实现
async fn handle_list_action(action: IngListArg, ctx: &mut Context) -> Result<()> {
    let resp = api::list_statuses(&ctx.client, action.r#type.as_str(), &action).await?;

    match (action.no_comment, ctx.json) {
        (true, true) => ctx.terminal.write_json(&resp),
        (true, false) => {
            for x in resp {
                ctx.terminal.writeln(x.format()?)?;
            }
            Ok(())
        }
        (false, true) => {
            let mut details = Vec::with_capacity(resp.len());
            for i in resp {
                details.push(api::get_status_with_comment(&ctx.client, i).await?);
            }
            ctx.terminal.write_json(&details)
        }
        (false, false) => {
            for v in resp {
                ctx.terminal.writeln(
                    api::get_status_with_comment(&ctx.client, v)
                        .await?
                        .format()?,
                )?;
            }
            Ok(())
        }
    }
}

/// 删除实现
async fn handle_delete_action(action: IngDelete, ctx: &mut Context) -> Result<()> {
    if let Some(cid) = action.comment_id {
        let status = api::delete_status_comment(&ctx.client, action.id, cid).await?;
        if ctx.json {
            ctx.terminal.write_json(&DeletedCommentBody {
                id: action.id,
                comment_id: cid,
                deleted: true,
            })
        } else {
            ctx.terminal
                .writeln(format!("[{}] {status}", "Ok".bright_green()))
        }
    } else {
        let status = api::delete_status(&ctx.client, action.id).await?;
        if ctx.json {
            ctx.terminal.write_json(&DeletedBody {
                id: action.id,
                deleted: true,
            })
        } else {
            ctx.terminal
                .writeln(format!("[{}] {status}", "Ok".bright_green()))
        }
    }
}

/// 发布闪存实现
async fn handle_create_action(action: IngContent, ctx: &mut Context) -> Result<()> {
    action.validate()?;
    let (status, created) = api::create_status(&ctx.client, action.to_json()).await?;
    if ctx.json {
        match created {
            Some(ing) => ctx.terminal.write_json(&ing),
            None => ctx.terminal.write_json(&serde_json::json!({ "id": null })),
        }
    } else {
        ctx.terminal
            .writeln(format!("[{}] {status}", "Ok".bright_green()))
    }
}

/// 回复功能实现
async fn handle_replay_action(action: IngReplayContent, ctx: &mut Context) -> Result<()> {
    let status = api::create_comment(&ctx.client, action.id, action.content).await?;
    if ctx.json {
        ctx.terminal.write_json(&IdBody { id: action.id })
    } else {
        ctx.terminal
            .writeln(format!("[{}] {status}", "Ok".bright_green()))
    }
}

/// 处理单条展示信息
async fn handle_show_action(action: IngShowDetail, ctx: &mut Context) -> Result<()> {
    let res = api::get_status(&ctx.client, action.id).await?;

    if action.comments {
        let r = api::get_status_with_comment(&ctx.client, res).await?;
        if ctx.json {
            ctx.terminal.write_json(&r)
        } else {
            ctx.terminal.writeln(r.format()?)
        }
    } else if ctx.json {
        ctx.terminal.write_json(&res)
    } else {
        ctx.terminal.writeln(res.format()?)
    }
}
