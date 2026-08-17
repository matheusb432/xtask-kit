use anyhow::Result;
use clap::Args;

use crate::{process, task::Step, verbs::test};

#[derive(Args)]
pub(crate) struct ShipArguments {
    /// Skip the test preflight.
    #[arg(short = 'f', long)]
    force: bool,
}

pub(crate) fn run(arguments: &ShipArguments) -> Result<()> {
    if arguments.force {
        eprintln!("ship: skipping the test preflight");
    } else {
        test::run_all()?;
    }
    process::run_step(&Step::new(
        "ship",
        "cargo",
        ["build", "--release", "--workspace"],
    ))
}
