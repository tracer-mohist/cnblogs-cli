use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Debug, Args)]
pub(crate) struct ImageCommand {
    #[clap(subcommand)]
    pub(crate) commands: ImageAction,
}

#[derive(Debug, Subcommand)]
pub(crate) enum ImageAction {
    /// Upload a local image (`metaWeblog.newMediaObject`).
    Upload(UploadArgs),
}

#[derive(Debug, Args)]
pub(crate) struct UploadArgs {
    /// Local image path (png / jpg / jpeg / gif / webp / svg)
    pub(crate) path: PathBuf,

    /// Print the `MetaWeblog` request without sending it
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}
