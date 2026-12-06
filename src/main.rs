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

mod api;
mod commands;
mod context;
mod display;
mod logic;
mod models;
mod tools;

use clap::Parser;
use commands::Cli;
use context::Context;

#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    let mut ctx = Context::new()?;
    ctx.json = cli.json;
    logic::run(cli, &mut ctx).await?;
    Ok(())
}
