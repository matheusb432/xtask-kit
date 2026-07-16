//! Test runner.

use anyhow::Result;
use clap::{Args, ValueEnum};

use crate::{
    process::{self, Status},
    verb::Verb,
};

#[derive(Args)]
pub(crate) struct TestArguments {
    /// Show full test output.
    #[arg(long)]
    pub(crate) verbose: bool,
    /// Test scope.
    #[arg(
        long,
        value_enum,
        default_value_t = Scope::Unit,
        default_value_ifs = [("e2e", "true", "e2e"), ("all", "true", "all")]
    )]
    pub(crate) scope: Scope,
    /// Shorthand for `--scope e2e`.
    #[arg(long, conflicts_with_all = ["all", "scope"])]
    e2e: bool,
    /// Shorthand for `--scope all`.
    #[arg(long, conflicts_with = "scope")]
    all: bool,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Scope {
    Unit,
    E2e,
    All,
}

impl std::fmt::Display for Scope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Unit => "unit",
            Self::E2e => "e2e",
            Self::All => "all",
        })
    }
}

pub(crate) fn run(scope: Scope, verbose: bool) -> Result<()> {
    if verbose {
        eprintln!("running {scope} tests (verbose)…");
    }
    // Replace with the project test command.
    process::run(Verb::TEST.as_str(), "true", &[])?;
    process::result(Verb::TEST, Status::Pass);
    Ok(())
}
