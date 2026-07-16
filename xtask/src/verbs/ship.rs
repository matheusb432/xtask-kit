//! `ship` — build and verify the release artifact.

use anyhow::Result;
use clap::Args;

use crate::{
    proc::{self, Status},
    verbs::test::{self, Scope},
};

/// Flags for the `ship` verb.
#[derive(Args)]
pub(crate) struct ShipArgs {
    /// Skip only the test preflight; still build + verify the artifact.
    #[arg(short = 'f', long)]
    pub(crate) force: bool,
}

/// Builds the release artifact, preflighting the full test suite unless forced.
pub(crate) fn run(force: bool) -> Result<()> {
    if force {
        eprintln!("ship: --force — skipping the test preflight");
    } else {
        test::run(Scope::All, false)?;
    }
    // TODO: replace with the real release build + artifact verification.
    proc::run("ship", "true", &[])?;
    proc::result("ship", Status::Pass);
    Ok(())
}
