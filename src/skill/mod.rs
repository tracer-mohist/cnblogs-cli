//! Read-only agent self-discovery guide (`cnblogs skill`).
//!
//! No network, no credential reads, and no filesystem writes.
//! Not a publish facade: use `post` / `category` / `image` for writes.

mod guide;

#[cfg(test)]
mod drift_tests;

use crate::shared::error::Result;
use crate::shared::output::Terminal;

pub(crate) use guide::{document, render_text};

/// Print the agent guide to stdout (human text or `--json`).
pub(crate) fn run(json: bool) -> Result<()> {
    let mut terminal = Terminal::new();
    if json {
        terminal.write_json(&document())
    } else {
        terminal.write(render_text())
    }
}
