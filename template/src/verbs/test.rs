//! `test` — the repo's test suite.

use anyhow::Result;
use clap::Args;

use crate::proc::{self, Status};

/// Flags for the `test` verb; clap enforces the `--e2e`/`--all` exclusivity.
#[derive(Args)]
pub(crate) struct TestArgs {
    /// Stream full tool logs live instead of the terse default.
    #[arg(long)]
    pub(crate) verbose: bool,
    /// E2E-only scope (mutually exclusive with `--all`).
    #[arg(long, conflicts_with = "all")]
    e2e: bool,
    /// Full suite — unit + e2e (mutually exclusive with `--e2e`).
    #[arg(long)]
    all: bool,
}

impl TestArgs {
    /// The scope the flags select; unit by default.
    pub(crate) fn scope(&self) -> Scope {
        match (self.e2e, self.all) {
            (true, _) => Scope::E2e,
            (_, true) => Scope::All,
            _ => Scope::Unit,
        }
    }
}

/// Which part of the suite runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    Unit,
    E2e,
    All,
}

impl Scope {
    fn as_str(self) -> &'static str {
        match self {
            Self::Unit => "unit",
            Self::E2e => "e2e",
            Self::All => "all",
        }
    }
}

/// Runs the selected scope. Stub — replace the noop with the real runner,
/// e.g. `proc::run("test", "cargo", &["test", "--quiet"])`.
pub(crate) fn run(scope: Scope, verbose: bool) -> Result<()> {
    if verbose {
        eprintln!("running {} tests (verbose)…", scope.as_str());
    }
    // TODO: replace with the real runner for the selected scope.
    proc::run("test", "true", &[])?;
    proc::result("test", Status::Pass);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(e2e: bool, all: bool) -> TestArgs {
        TestArgs {
            verbose: false,
            e2e,
            all,
        }
    }

    #[test]
    fn flags_select_the_scope() {
        assert_eq!(args(false, false).scope(), Scope::Unit);
        assert_eq!(args(true, false).scope(), Scope::E2e);
        assert_eq!(args(false, true).scope(), Scope::All);
    }
}
