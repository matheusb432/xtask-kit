use anyhow::{Result, bail};
use clap::Args;

#[derive(Args)]
pub(crate) struct UpArguments {
    /// Use the release profile.
    #[arg(short = 'r', long)]
    release: bool,
}

pub(crate) fn run(arguments: &UpArguments) -> Result<()> {
    let profile = if arguments.release {
        "release"
    } else {
        "debug"
    };
    bail!("up is not configured for the {profile} profile")
}
