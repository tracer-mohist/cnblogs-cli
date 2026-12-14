use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Debug, Args)]
pub(crate) struct ImageCommand {
    #[clap(subcommand)]
    pub(crate) commands: ImageAction,
}

/// Upload images for use in posts.
#[derive(Debug, Subcommand)]
pub(crate) enum ImageAction {
    /// Upload a local image (`POST /posts/body/images`).
    Upload(UploadArgs),
}

#[derive(Debug, Args)]
pub(crate) struct UploadArgs {
    /// Local image path (png / jpg / jpeg / gif / webp / svg)
    pub(crate) path: PathBuf,

    /// Print the upload request without sending it
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
}
