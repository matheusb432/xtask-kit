use anyhow::Result;
use clap::Args;

use crate::{process, task::Step};

const APP_PACKAGE: &str = "xtk-web-example";

#[derive(Args)]
pub(crate) struct UpArguments {
    /// Use the release profile.
    #[arg(short = 'r', long)]
    release: bool,
}

pub(crate) fn run(arguments: &UpArguments) -> Result<()> {
    process::run_step(
        &Step::new("up", "cargo", ["run", "-p", APP_PACKAGE])
            .with_arguments(arguments.release.then_some("--release")),
    )
}
