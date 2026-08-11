//! Test runner.

use anyhow::Result;
use clap::{Args, Subcommand};
use xtk_test::{OutputPath, Run};

use crate::{process, project, task::Step};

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

pub(crate) fn run(arguments: &TestArguments) -> Result<()> {
    match &arguments.command {
        Some(TestCommand::Coverage(coverage)) => test_coverage(&coverage.arguments_extra),
        None => run_tests(arguments.verbose, arguments.json),
    }
}

pub(crate) fn run_all() -> Result<()> {
    run_tests(false, false)
}

fn run_tests(verbose: bool, json: bool) -> Result<()> {
    Run::try_new("test", project::tests()?)?
        .verbose(verbose)
        .json(json)
        .output_path(OutputPath::default())
        .execute()?;

    Ok(())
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
    let mut step = Step::new(
        "test coverage",
        "cargo",
        ["+stable", "llvm-cov", "--workspace"],
    );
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
    fn test_coverage_uses_stable_and_forwards_cargo_llvm_cov_arguments() {
        let step = test_coverage_step(&["--show-missing-lines".to_string()]);

        assert_eq!(step.label(), "test coverage");
        assert_eq!(step.program(), "cargo");
        assert_eq!(
            step.arguments(),
            [
                "+stable",
                "llvm-cov",
                "--workspace",
                "--quiet",
                "--show-missing-lines"
            ]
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
