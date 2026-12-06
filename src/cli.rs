use std::fmt;

use clap::{Parser, Subcommand, ValueEnum};

use crate::auth::command::UserCommand;
use crate::fav::command::FaverateCommand;
use crate::ing::command::IngAction;
use crate::news::command::NewsCommand;
use crate::post::command::PostCommand;

#[derive(Debug, Parser)]
#[command(name = "cnblogs", about = "博客园CLI工具", version)]
pub(crate) struct Cli {
    #[arg(long, short = 'j', default_value = "false", global = true)]
    pub(crate) json: bool,
    #[arg(long, short = 'v', global = true, help = "显示详细信息")]
    pub(crate) verbose: bool,
    #[arg(long, short = 's', global = true, default_value_t = Style::Pretty, help = "输出样式")]
    pub(crate) style: Style,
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
    News(NewsCommand),
    Fav(FaverateCommand),
}

#[derive(Clone, Debug, ValueEnum, PartialEq, Eq)]
pub(crate) enum Style {
    #[clap(name = "json", help = "JSON格式输出")]
    Json,
    #[clap(name = "pretty", help = "美化输出格式输出")]
    Pretty,
    #[clap(name = "quiet", help = "禁用输出")]
    Quiet,
}

impl fmt::Display for Style {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json => write!(f, "json"),
            Self::Pretty => write!(f, "pretty"),
            Self::Quiet => write!(f, "quiet"),
        }
    }
}

// 验证不能为零
pub(crate) fn validate_non_zero_id(s: &str) -> Result<u64, String> {
    let id = s
        .parse::<u64>()
        .map_err(|_err| format!("'{s}' 不是有效的数字"))?;

    if id == 0 {
        Err("ID不能为0".to_owned())
    } else {
        Ok(id)
    }
}

pub(crate) fn validate_non_string(s: &str) -> Result<String, String> {
    let res = s
        .parse::<String>()
        .map_err(|_err| format!("'{s}' 不是有效的字符串"))?;

    if res.is_empty() {
        Err("ID不能为0".to_owned())
    } else {
        Ok(res)
    }
}
