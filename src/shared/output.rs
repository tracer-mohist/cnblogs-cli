//! Terminal output helpers.
//!

use std::fmt::Display;
use std::io::IsTerminal;
use std::io::Write;

use anstream::{AutoStream, ColorChoice};

use crate::shared::error::Result;

#[derive(Debug)]
pub(crate) struct Terminal {
    pub(crate) stdout: AutoStream<std::io::Stdout>,
    pub(crate) stderr: AutoStream<std::io::Stderr>,
}

impl Terminal {
    pub(crate) fn new() -> Self {
        let use_color = std::io::stdout().is_terminal();

        let color_choice = if use_color {
            ColorChoice::Auto
        } else {
            ColorChoice::Never
        };
        let stdout = AutoStream::new(std::io::stdout(), color_choice);
        let stderr = AutoStream::new(std::io::stderr(), color_choice);
        Self { stdout, stderr }
    }

    pub(crate) fn write(&mut self, msg: impl Display) -> Result<()> {
        write!(self.stdout, "{msg}")?;
        Ok(())
    }

    /// Write a line to stdout.
    pub(crate) fn writeln(&mut self, message: impl Display) -> Result<()> {
        writeln!(self.stdout, "{message}")?;
        Ok(())
    }

    /// Print a line to stderr (warnings / deprecation notices).
    pub(crate) fn writeln_err(&mut self, message: impl Display) -> Result<()> {
        writeln!(self.stderr, "{message}")?;
        Ok(())
    }
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}
