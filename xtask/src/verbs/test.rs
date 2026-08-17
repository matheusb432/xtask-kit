use anyhow::Result;
use clap::{Args, Subcommand};
use xtk_test::{OutputPath, Run, Test, TestCountDiscovery, surface};

use crate::{process, task::Step, verbs::Verb};

#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
pub(crate) struct TestArguments {
    #[command(subcommand)]
    command: Option<TestCommand>,
    /// Stream full test output live; the log still captures it.
    #[arg(long)]
    verbose: bool,
    /// Emit one JSON report to stdout.
    #[arg(long)]
    json: bool,
    /// Extra cargo test arguments.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    cargo_arguments: Vec<String>,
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
        None => run_tests(
            &arguments.cargo_arguments,
            arguments.verbose,
            arguments.json,
        ),
    }
}

pub(crate) fn run_all() -> Result<()> {
    run_tests(&[], false, false)
}

fn run_tests(cargo_arguments: &[String], verbose: bool, json: bool) -> Result<()> {
    Run::try_new(Verb::TEST.as_str(), tests(cargo_arguments)?)?
        .verbose(verbose)
        .json(json)
        .output_path(OutputPath::default())
        .execute()?;

    Ok(())
}

fn tests(cargo_arguments: &[String]) -> Result<Vec<Test>> {
    let emits_summary = cargo_test_emits_summary(cargo_arguments);
    let test = Test::try_new(
        "workspace",
        if emits_summary {
            surface::CARGO
        } else {
            surface::OPAQUE
        },
        "cargo",
    )?
    .args(cargo_test_arguments(cargo_arguments));
    let test = if emits_summary {
        test.test_count_discovery(TestCountDiscovery::CARGO_TEST_HARNESS)
            .verbose_arguments(["--", "--nocapture"])
    } else {
        test
    };
    Ok(vec![test])
}

fn cargo_test_arguments(arguments_extra: &[String]) -> Vec<String> {
    let mut arguments = vec!["test".to_string()];
    if !cargo_package_scope_is_explicit(arguments_extra) {
        arguments.push("--workspace".to_string());
    }
    arguments.extend(arguments_extra.iter().cloned());
    arguments
}

fn cargo_package_scope_is_explicit(arguments: &[String]) -> bool {
    arguments
        .iter()
        .take_while(|argument| argument.as_str() != "--")
        .any(|argument| {
            matches!(
                argument.as_str(),
                "-p" | "--package" | "--workspace" | "--all" | "--manifest-path"
            ) || argument.starts_with("-p=")
                || argument.starts_with("--package=")
                || argument.starts_with("--manifest-path=")
        })
}

fn cargo_test_emits_summary(arguments: &[String]) -> bool {
    !arguments.iter().any(|argument| {
        matches!(
            argument.as_str(),
            "-h" | "--help" | "--list" | "--no-run" | "--version"
        )
    })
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
    let mut arguments = vec!["llvm-cov".to_string()];
    if !cargo_package_scope_is_explicit(arguments_extra) {
        arguments.push("--workspace".to_string());
    }
    if !coverage_output_is_explicit(arguments_extra) {
        arguments.push("--quiet".to_string());
    }
    Step::new("test coverage", "cargo", arguments).with_arguments(arguments_extra.iter().cloned())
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
    use super::{
        cargo_test_arguments, cargo_test_emits_summary, coverage_cleanup_is_required,
        coverage_output_is_explicit, test_coverage_step,
    };

    #[test]
    fn cargo_test_defaults_to_the_workspace() {
        assert_eq!(
            cargo_test_arguments(&["--no-run".to_string()]),
            ["test", "--workspace", "--no-run"]
        );
    }

    #[test]
    fn cargo_test_preserves_a_package_scope() {
        assert_eq!(
            cargo_test_arguments(&[
                "-p".to_string(),
                "selected-package".to_string(),
                "--no-run".to_string()
            ]),
            ["test", "-p", "selected-package", "--no-run"]
        );
    }

    #[test]
    fn cargo_test_execution_only_modes_do_not_require_a_summary() {
        for argument in ["--help", "--list", "--no-run", "--version"] {
            assert!(!cargo_test_emits_summary(&[argument.to_string()]));
        }
        assert!(cargo_test_emits_summary(&["selected-test".to_string()]));
    }

    #[test]
    fn test_coverage_defaults_to_workspace_and_quiet() {
        let step = test_coverage_step(&["--show-missing-lines".to_string()]);

        assert_eq!(
            step.arguments(),
            ["llvm-cov", "--workspace", "--quiet", "--show-missing-lines"]
        );
    }

    #[test]
    fn test_coverage_preserves_a_package_scope() {
        let step = test_coverage_step(&["--package=xtask".to_string()]);

        assert_eq!(step.arguments(), ["llvm-cov", "--quiet", "--package=xtask"]);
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
