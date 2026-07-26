//! Test runner.

use anyhow::Result;
use clap::{Args, ValueEnum};
use xtk_test::{Run, RunConfig};

use crate::project;

#[expect(
    clippy::struct_excessive_bools,
    reason = "CLI flags map directly to Clap arguments"
)]
#[derive(Args)]
pub(crate) struct TestArguments {
    /// Stream full test output live; the log still captures it.
    #[arg(long)]
    pub(crate) verbose: bool,
    /// Emit one JSON report to stdout.
    #[arg(long)]
    pub(crate) json: bool,
    /// Provide an evidence directory to e2e tests and save report.json.
    #[arg(long)]
    pub(crate) evidences: bool,
    /// Test scope.
    #[arg(
        long,
        value_enum,
        default_value_t = project::TEST_SCOPE_DEFAULT,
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

const SCOPE_E2E: &str = "e2e";
const SCOPE_ALL: &str = "all";

pub(crate) fn run(arguments: &TestArguments) -> Result<()> {
    run_scope(
        arguments.scope,
        arguments.verbose,
        arguments.json,
        arguments.evidences,
    )
}

pub(crate) fn run_all() -> Result<()> {
    run_scope(Scope::All, false, false, false)
}

fn run_scope(scope: Scope, verbose: bool, json: bool, evidences: bool) -> Result<()> {
    let (scope, tests) = selected_tests(scope);

    Run::new(scope, tests)
        .config(RunConfig::default())
        .verbose(verbose)
        .json(json)
        .evidences_from_cargo_manifest(evidences, include_str!("../../Cargo.toml"))?
        .execute()?;

    Ok(())
}

fn selected_tests(scope: Scope) -> (&'static str, Vec<xtk_test::Test>) {
    match scope {
        Scope::Unit => ("test", project::tests_unit()),
        Scope::E2e => (SCOPE_E2E, project::tests_e2e()),
        Scope::All => {
            let mut tests = project::tests_unit();
            tests.extend(project::tests_e2e());
            (SCOPE_ALL, tests)
        }
    }
}
