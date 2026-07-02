//! `test` — the repo's test suite.

use anyhow::Result;
use clap::{Args, ValueEnum};

use crate::proc::{self, Status};

/// Flags for the `test` verb.
#[derive(Args)]
pub(crate) struct TestArgs {
    /// Stream full tool logs live instead of the terse default.
    #[arg(long)]
    pub(crate) verbose: bool,
    /// Which part of the suite to run.
    #[arg(long, value_enum, default_value_t = Scope::Unit)]
    pub(crate) scope: Scope,
}

/// Which part of the suite runs; clap parses `--scope` straight into this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Scope {
    Unit,
    E2e,
    All,
}

impl std::fmt::Display for Scope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unit => "unit",
            Self::E2e => "e2e",
            Self::All => "all",
        })
    }
}

/// Runs the selected scope. Stub — replace the noop with the real runner,
/// e.g. `proc::run("test", "cargo", &["test", "--quiet"])`.
pub(crate) fn run(scope: Scope, verbose: bool) -> Result<()> {
    if verbose {
        eprintln!("running {scope} tests (verbose)…");
    }
    // TODO: replace with the real runner for the selected scope.
    proc::run("test", "true", &[])?;
    proc::result("test", Status::Pass);
    Ok(())
}
