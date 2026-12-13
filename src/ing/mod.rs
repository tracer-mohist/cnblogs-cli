//! Status (ing) commands: list, show, create, reply, delete.

pub(crate) mod api;
pub(crate) mod command;
pub(crate) mod format;
pub(crate) mod model;
pub(crate) mod strings;

use owo_colors::OwoColorize;
use serde_json::json;

use crate::shared::context::Context;
use crate::shared::error::Result;
use crate::shared::json_out::{DeletedBody, DeletedCommentBody, IdBody};
use crate::shared::urls::{self, COMMENTS_PATH};
use crate::shared::write_guard::{emit_dry_run, require_yes};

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

async fn handle_delete_action(action: IngDelete, ctx: &mut Context) -> Result<()> {
    if action.dry_run {
        let status_base = urls::status_url();
        let (target, body) = if let Some(cid) = action.comment_id {
            (
                format!("{status_base}{id}/{COMMENTS_PATH}/{cid}", id = action.id),
                json!({}),
            )
        } else {
            (format!("{status_base}{id}", id = action.id), json!({}))
        };
        return emit_dry_run(&mut ctx.terminal, ctx.json, "DELETE", &target, body, &[]);
    }

    require_yes(action.yes)?;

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

async fn handle_create_action(action: IngContent, ctx: &mut Context) -> Result<()> {
    action.validate()?;
    let dry_run = action.dry_run;
    let body = action.to_json();

    if dry_run {
        return emit_dry_run(
            &mut ctx.terminal,
            ctx.json,
            "POST",
            &urls::status_url(),
            body,
            &[],
        );
    }

    let (status, created) = api::create_status(&ctx.client, body).await?;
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

async fn handle_replay_action(action: IngReplayContent, ctx: &mut Context) -> Result<()> {
    let target = format!(
        "{base}{id}/{COMMENTS_PATH}",
        base = urls::status_url(),
        id = action.id
    );
    let body = json!({ "content": action.content });

    if action.dry_run {
        return emit_dry_run(&mut ctx.terminal, ctx.json, "POST", &target, body, &[]);
    }

    let status = api::create_comment(&ctx.client, action.id, action.content).await?;
    if ctx.json {
        ctx.terminal.write_json(&IdBody { id: action.id })
    } else {
        ctx.terminal
            .writeln(format!("[{}] {status}", "Ok".bright_green()))
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::error::Error;
    use crate::shared::write_guard::DryRunReport;

    #[test]
    fn delete_requires_yes_unless_dry_run() {
        let err = require_yes(false).unwrap_err();
        assert!(matches!(err, Error::Usage(_)));
        assert_eq!(err.exit_code(), 2);
        assert!(require_yes(true).is_ok());
    }

    #[test]
    fn create_dry_run_report_includes_is_private() {
        let body = IngContent {
            content: Some("hello".into()),
            is_private: true,
            tag: vec![],
            dry_run: true,
        }
        .to_json();
        let target = urls::status_url();
        let report = DryRunReport::new("POST", &target, body, &[]);
        assert!(report.dry_run);
        assert_eq!(report.method, "POST");
        assert_eq!(report.target, target);
        assert_eq!(report.body["isPrivate"], true);
        assert_eq!(report.body["content"], "hello");
        assert_eq!(report.body["clientType"], 13);
    }

    #[test]
    fn delete_dry_run_targets_status_and_comment() {
        let status_base = urls::status_url();
        let status_target = format!("{status_base}42");
        let status_report = DryRunReport::new("DELETE", &status_target, json!({}), &[]);
        assert_eq!(status_report.method, "DELETE");
        assert_eq!(status_report.target, status_target);
        assert_eq!(status_report.body, json!({}));

        let comment_target = format!("{status_base}42/{COMMENTS_PATH}/7");
        let comment_report = DryRunReport::new("DELETE", &comment_target, json!({}), &[]);
        assert_eq!(comment_report.target, comment_target);
    }

    #[test]
    fn replay_dry_run_body_is_content_only() {
        let target = format!("{}9/{COMMENTS_PATH}", urls::status_url());
        let body = json!({ "content": "nice" });
        let report = DryRunReport::new("POST", &target, body, &[]);
        assert_eq!(report.body["content"], "nice");
        assert!(report.body.get("password").is_none());
    }
}
