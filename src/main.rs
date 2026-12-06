//! 博客园 API 和 CLI 的封装。
// Binary-only crate: former lib surface stays as modules. Items that were
// exported (and thus skipped by dead_code / avoid-breaking-exported-api) are
// kept for parity; do not treat these allows as a license to grow unused API.
#![allow(
    dead_code,
    reason = "former lib API kept as crate-private modules without pruning"
)]
#![allow(
    clippy::struct_field_names,
    reason = "CacheDir.cache_dir naming predates binary-only crate; avoid-breaking-exported-api no longer applies"
)]
#![allow(
    clippy::wrong_self_convention,
    reason = "IngContent::to_json(self) predates binary-only crate; avoid-breaking-exported-api no longer applies"
)]

mod auth;
mod cli;
mod fav;
mod ing;
mod news;
mod post;
mod shared;

use std::process::ExitCode;

use clap::Parser;

use cli::{Cli, Commands};
use shared::context::Context;
use shared::error::{Error, Result};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => return exit_clap_error(err),
    };
    let json = cli.json;
    match try_main(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            #[expect(
                clippy::print_stderr,
                reason = "process-level errors must go to stderr before ExitCode"
            )]
            {
                if json {
                    eprintln!("{}", err.to_json_string());
                } else {
                    eprintln!("{err}");
                }
            }
            err.process_exit_code()
        }
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "clap::Error::exit consumes self"
)]
fn exit_clap_error(err: clap::Error) -> ExitCode {
    // Help / version go through clap's normal printer (often stdout).
    if !err.use_stderr() {
        err.exit();
    }

    if args_request_json() {
        let message = err.render().to_string();
        let trimmed = message.trim().to_owned();
        #[expect(
            clippy::print_stderr,
            reason = "JSON clap usage errors must go to stderr"
        )]
        {
            eprintln!("{}", Error::Usage(trimmed).to_json_string());
        }
        return ExitCode::from(2);
    }

    err.exit();
}

/// Detect `-j` / `--json` from argv when clap parsing already failed.
fn args_request_json() -> bool {
    std::env::args().skip(1).any(|arg| {
        arg == "--json"
            || arg == "-j"
            || (arg.starts_with('-') && !arg.starts_with("--") && arg.contains('j'))
    })
}

async fn try_main(cli: Cli) -> Result<()> {
    let mut ctx = Context::new()?;
    ctx.json = cli.json;
    run(cli, &mut ctx).await
}

async fn run(cli: Cli, ctx: &mut Context) -> Result<()> {
    match cli.commands {
        Commands::User(action) => auth::endpoint(action, ctx).await,
        Commands::Fav(action) => fav::endpoint(action, ctx).await,
        Commands::Ing { action } => ing::endpoint(action, ctx).await,
        Commands::News(action) => news::endpoint(action, ctx).await,
        Commands::Post(action) => post::endpoint(action, ctx).await,
    }
}
