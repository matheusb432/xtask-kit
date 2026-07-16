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
        default_value_t = Scope::All,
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

    process::run(
        Verb::TEST.as_str(),
        "cargo",
        &cargo_arguments(scope, verbose),
    )?;
    process::result(Verb::TEST, Status::Pass);
    Ok(())
}

fn cargo_arguments(scope: Scope, verbose: bool) -> Vec<&'static str> {
    let mut arguments = vec!["test"];
    if !verbose {
        arguments.push("--quiet");
    }
    match scope {
        Scope::Unit => arguments.extend(["--workspace", "--lib", "--bins"]),
        Scope::E2e => arguments.extend(["-p", "xtask-kit-e2e", "--tests"]),
        Scope::All => arguments.push("--workspace"),
    }
    if verbose {
        arguments.extend(["--", "--nocapture"]);
    }
    arguments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_arguments_match_scope_and_verbosity() {
        assert_eq!(
            cargo_arguments(Scope::All, false),
            ["test", "--quiet", "--workspace"]
        );
        assert_eq!(
            cargo_arguments(Scope::Unit, false),
            ["test", "--quiet", "--workspace", "--lib", "--bins"]
        );
        assert_eq!(
            cargo_arguments(Scope::E2e, false),
            ["test", "--quiet", "-p", "xtask-kit-e2e", "--tests"]
        );
        assert_eq!(
            cargo_arguments(Scope::E2e, true),
            [
                "test",
                "-p",
                "xtask-kit-e2e",
                "--tests",
                "--",
                "--nocapture"
            ]
        );
    }
}
