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

#[cfg(test)]
mod tests {
    use clap::{Command, CommandFactory};

    use super::Cli;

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
