//! Test runner.

use anyhow::Result;
use clap::{Args, Subcommand, ValueEnum};
use xtk_test::{Run, RunConfig};

use crate::{process, project, task::Step};

#[expect(
    clippy::struct_excessive_bools,
    reason = "CLI flags map directly to Clap arguments"
)]
#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
pub(crate) struct TestArguments {
    #[command(subcommand)]
    command: Option<TestCommand>,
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

#[derive(Subcommand)]
enum TestCommand {
    /// Collect workspace test coverage with cargo-llvm-cov.
    Coverage(TestCoverageArguments),
}

#[derive(Args)]
#[command(disable_help_flag = true)]
struct TestCoverageArguments {
    /// Extra cargo-llvm-cov arguments; output defaults to --quiet when unspecified.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    arguments_extra: Vec<String>,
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
    match &arguments.command {
        Some(TestCommand::Coverage(coverage)) => test_coverage(&coverage.arguments_extra),
        None => run_scope(
            arguments.scope,
            arguments.verbose,
            arguments.json,
            arguments.evidences,
        ),
    }
}

pub(crate) fn run_all() -> Result<()> {
    run_scope(Scope::All, false, false, false)
}

fn run_scope(scope: Scope, verbose: bool, json: bool, evidences: bool) -> Result<()> {
    let (scope, tests) = selected_tests(scope);

    Run::try_new(scope, tests)?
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

fn test_coverage(arguments_extra: &[String]) -> Result<()> {
    process::run_step(&test_coverage_step(arguments_extra))?;
    if coverage_cleanup_is_required(arguments_extra) {
        process::run_step(&Step::new(
            "clean coverage artifacts",
            "cargo",
            ["clean", "--target-dir", "target/llvm-cov-target"],
        ))?;
    }
    Ok(())
}

fn test_coverage_step(arguments_extra: &[String]) -> Step {
    let mut step = Step::new("test coverage", "cargo", ["llvm-cov", "--workspace"]);
    if !coverage_output_is_explicit(arguments_extra) {
        step = step.with_arguments(["--quiet"]);
    }
    step.with_arguments(arguments_extra.iter().cloned())
}

fn coverage_cleanup_is_required(arguments: &[String]) -> bool {
    !arguments
        .iter()
        .take_while(|argument| argument.as_str() != "--")
        .any(|argument| matches!(argument.as_str(), "-h" | "--help" | "--no-report"))
}

fn coverage_output_is_explicit(arguments: &[String]) -> bool {
    arguments
        .iter()
        .take_while(|argument| argument.as_str() != "--")
        .any(|argument| {
            matches!(argument.as_str(), "--quiet" | "--verbose")
                || argument.strip_prefix('-').is_some_and(|flags| {
                    !flags.is_empty() && flags.bytes().all(|flag| matches!(flag, b'q' | b'v'))
                })
        })
}

#[cfg(test)]
mod tests {
    use super::{coverage_cleanup_is_required, coverage_output_is_explicit, test_coverage_step};

    #[test]
    fn test_coverage_forwards_cargo_llvm_cov_arguments() {
        let step = test_coverage_step(&["--show-missing-lines".to_string()]);

        assert_eq!(step.label(), "test coverage");
        assert_eq!(step.program(), "cargo");
        assert_eq!(
            step.arguments(),
            ["llvm-cov", "--workspace", "--quiet", "--show-missing-lines"]
        );
    }

    #[test]
    fn test_coverage_preserves_explicit_output_options_before_test_arguments() {
        for option in ["-q", "-v", "-vv", "--quiet", "--verbose"] {
            assert!(coverage_output_is_explicit(&[option.to_string()]));
        }
        assert!(!coverage_output_is_explicit(&[
            "--".to_string(),
            "--verbose".to_string(),
        ]));
    }

    #[test]
    fn test_coverage_cleanup_requires_a_generated_report() {
        assert!(!coverage_cleanup_is_required(&["--help".to_string()]));
        assert!(!coverage_cleanup_is_required(&["--no-report".to_string()]));
        assert!(coverage_cleanup_is_required(&[
            "--".to_string(),
            "--help".to_string(),
        ]));
    }
}
