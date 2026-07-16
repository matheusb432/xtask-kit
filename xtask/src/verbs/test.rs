//! `test` — the repo's test suite.

use anyhow::Result;
use clap::{Args, ValueEnum};

use crate::proc::{self, Status};

/// Flags for the `test` verb. `--e2e`/`--all` are parse-time shorthands that feed `--scope`
/// through clap's conditional defaults; handlers only ever see a [`Scope`].
#[derive(Args)]
pub(crate) struct TestArgs {
    /// Stream full tool logs live instead of the terse default.
    #[arg(long)]
    pub(crate) verbose: bool,
    /// Which part of the suite to run.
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

/// Runs the selected scope.
pub(crate) fn run(scope: Scope, verbose: bool) -> Result<()> {
    if verbose {
        eprintln!("running {scope} tests (verbose)…");
    }

    let mut args = vec!["test"];
    if !verbose {
        args.push("--quiet");
    }
    match scope {
        Scope::Unit => args.extend(["--workspace", "--lib", "--bins"]),
        Scope::E2e => args.extend(["-p", "xtask-kit-e2e", "--tests"]),
        Scope::All => args.push("--workspace"),
    }
    if verbose {
        args.extend(["--", "--nocapture"]);
    }

    proc::run("test", "cargo", &args)?;
    proc::result("test", Status::Pass);
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Parser)]
    struct Harness {
        #[command(flatten)]
        args: TestArgs,
    }

    fn scope_of(argv: &[&str]) -> Scope {
        Harness::try_parse_from(argv).unwrap().args.scope
    }

    #[test]
    fn shorthands_and_scope_agree() {
        assert_eq!(scope_of(&["t"]), Scope::All);
        assert_eq!(scope_of(&["t", "--e2e"]), Scope::E2e);
        assert_eq!(scope_of(&["t", "--all"]), Scope::All);
        assert_eq!(scope_of(&["t", "--scope", "e2e"]), Scope::E2e);
    }

    #[test]
    fn ambiguous_scope_selections_conflict() {
        assert!(Harness::try_parse_from(["t", "--e2e", "--all"]).is_err());
        assert!(Harness::try_parse_from(["t", "--scope", "unit", "--e2e"]).is_err());
        assert!(Harness::try_parse_from(["t", "--scope", "unit", "--all"]).is_err());
    }
}
