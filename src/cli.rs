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

/// Cnblogs post ids are signed 32-bit integers on the server (`int`).
pub(crate) const MAX_POST_ID: u64 = 2_147_483_647;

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

/// Parse a post id the write/`OpenAPI` servers can accept (`1..=i32::MAX`).
pub(crate) fn validate_post_id(s: &str) -> Result<u64, String> {
    let id = validate_non_zero_id(s)?;
    if id > MAX_POST_ID {
        Err(format!(
            "post id {id} exceeds the maximum supported value ({MAX_POST_ID})"
        ))
    } else {
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use clap::{Command, CommandFactory};

    use super::{Cli, MAX_POST_ID, validate_post_id};

    #[test]
    fn post_id_accepts_i32_max() {
        assert_eq!(
            validate_post_id(&MAX_POST_ID.to_string()).unwrap(),
            MAX_POST_ID
        );
        assert_eq!(validate_post_id("18314235").unwrap(), 18_314_235);
    }

    #[test]
    fn post_id_rejects_above_i32_max() {
        let err = validate_post_id("99999999999").unwrap_err();
        assert!(
            err.contains("exceeds the maximum supported value"),
            "err={err}"
        );
    }

    #[test]
    fn every_command_has_nonempty_about() {
        let root = Cli::command();
        let mut empty = Vec::new();
        collect_empty_abouts(&root, "cnblogs", &mut empty);
        assert!(
            empty.is_empty(),
            "empty clap about on: {}",
            empty.join(", ")
        );
    }

    fn collect_empty_abouts(cmd: &Command, path: &str, empty: &mut Vec<String>) {
        let about = cmd.get_about().map_or_default(ToString::to_string);
        if about.trim().is_empty() {
            empty.push(path.to_owned());
        }
        for child in cmd.get_subcommands() {
            // clap's synthetic `help` is not part of the CLI surface.
            if child.get_name() == "help" {
                continue;
            }
            let child_path = format!("{path} {}", child.get_name());
            collect_empty_abouts(child, &child_path, empty);
        }
    }
}
