use clap::{Parser, Subcommand};

use crate::auth::command::UserCommand;
use crate::category::command::CategoryCommand;
use crate::fav::command::FaverateCommand;
use crate::image::command::ImageCommand;
use crate::ing::command::IngAction;
use crate::news::command::NewsCommand;
use crate::post::command::PostCommand;
use crate::tag::command::TagCommand;

#[derive(Debug, Parser)]
#[command(
    name = "cnblogs",
    about = "Headless, agent-first CLI for Cnblogs",
    version
)]
pub(crate) struct Cli {
    /// Machine-readable JSON on stdout (errors as JSON on stderr)
    #[arg(long, short = 'j', default_value = "false", global = true)]
    pub(crate) json: bool,
    /// Verbose logging
    #[arg(long, short = 'v', global = true)]
    pub(crate) verbose: bool,
    #[command(subcommand)]
    pub(crate) commands: Commands,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Commands {
    User(UserCommand),
    Ing {
        #[command(subcommand)]
        action: IngAction,
    },
    Post(PostCommand),
    Category(CategoryCommand),
    Tag(TagCommand),
    Image(ImageCommand),
    News(NewsCommand),
    Fav(FaverateCommand),
    /// Print a read-only agent usage and decision guide (no network, no files)
    Skill,
}

/// Parse a non-zero positive id.
pub(crate) fn validate_non_zero_id(s: &str) -> Result<u64, String> {
    let id = s
        .parse::<u64>()
        .map_err(|_err| format!("'{s}' is not a valid number"))?;

    if id == 0 {
        Err("id must be non-zero".to_owned())
    } else {
        Ok(id)
    }
}
