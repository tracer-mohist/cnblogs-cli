//!
//! 输出统一管理
//!

use std::fmt::Display;
use std::io::IsTerminal;
use std::io::Write;

use anstream::{AutoStream, ColorChoice};
use anstyle::{AnsiColor, Color, Style};

use crate::shared::error::Result;

#[derive(Debug)]
pub(crate) struct Terminal {
    pub(crate) stdout: AutoStream<std::io::Stdout>,
    pub(crate) stderr: AutoStream<std::io::Stderr>,
    #[expect(
        dead_code,
        reason = "former crate-private API retained after binary-only migration"
    )]
    pub(crate) color_choice: ColorChoice,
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
        Self {
            stdout,
            stderr,
            color_choice,
        }
    }

    pub(crate) fn write(&mut self, msg: impl Display) -> Result<()> {
        write!(self.stdout, "{msg}")?;
        Ok(())
    }

    /// 打印信息（普通输出）
    pub(crate) fn writeln(&mut self, message: impl Display) -> Result<()> {
        writeln!(self.stdout, "{message}")?;
        Ok(())
    }

    /// Print a line to stderr (warnings / deprecation notices).
    pub(crate) fn writeln_err(&mut self, message: impl Display) -> Result<()> {
        writeln!(self.stderr, "{message}")?;
        Ok(())
    }

    /// 清除当前行
    #[expect(
        dead_code,
        reason = "former crate-private API retained after binary-only migration"
    )]
    pub(crate) fn clear_line(&mut self) -> Result<()> {
        write!(self.stdout, "\r\x1b[K")?;
        Ok(())
    }
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}
#[expect(
    dead_code,
    reason = "former crate-private API retained after binary-only migration"
)]
pub(crate) const fn blue_style() -> Style {
    Style::new().fg_color(Some(Color::Ansi(AnsiColor::Blue)))
}

#[expect(
    dead_code,
    reason = "former crate-private API retained after binary-only migration"
)]
pub(crate) const fn green_style() -> Style {
    Style::new().fg_color(Some(Color::Ansi(AnsiColor::Green)))
}

#[expect(
    dead_code,
    reason = "former crate-private API retained after binary-only migration"
)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verbosity {
    Verbose,
    Normal,
    Qiuet,
}
