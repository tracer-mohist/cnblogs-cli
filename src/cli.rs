use clap::{Parser, Subcommand};

use crate::auth::command::UserCommand;
use crate::category::command::CategoryCommand;
use crate::fav::command::FaverateCommand;
use crate::image::command::ImageCommand;
use crate::ing::command::IngAction;
use crate::news::command::NewsCommand;
use crate::post::command::PostCommand;

#[derive(Debug, Parser)]
#[command(name = "cnblogs", about = "博客园CLI工具", version)]
pub(crate) struct Cli {
    /// Machine-readable JSON on stdout (errors as JSON on stderr)
    #[arg(long, short = 'j', default_value = "false", global = true)]
    pub(crate) json: bool,
    #[arg(long, short = 'v', global = true, help = "显示详细信息")]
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
    Image(ImageCommand),
    News(NewsCommand),
    Fav(FaverateCommand),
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
