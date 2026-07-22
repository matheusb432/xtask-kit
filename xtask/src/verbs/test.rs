//! Test runner.

use anyhow::Result;
use clap::{Args, ValueEnum};

use crate::{
    gate::{self, Job, Kind},
    project,
    task::Step,
    verb::Verb,
};

#[derive(Args)]
pub(crate) struct TestArguments {
    /// Stream full test output live; the log still captures it.
    #[arg(long)]
    pub(crate) verbose: bool,
    /// Test scope.
    #[arg(
        long,
        value_enum,
        default_value_t = project::TEST.scope_default,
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

#[derive(Clone, Copy)]
pub(crate) struct CargoTestProfile {
    pub(crate) package_e2e: &'static str,
}

#[derive(Clone, Copy)]
pub(crate) struct TestProfile {
    pub(crate) scope_default: Scope,
    pub(crate) runner_cargo: Option<CargoTestProfile>,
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
    let profile = project::TEST;
    let job = Job::new(test_step(profile, scope, verbose), test_kind(profile));
    gate::run(Verb::TEST, &[job], verbose)
}

fn test_kind(profile: TestProfile) -> Kind {
    if profile.runner_cargo.is_some() {
        Kind::Cargo
    } else {
        Kind::Plain
    }
}

fn test_step(profile: TestProfile, scope: Scope, verbose: bool) -> Step {
    let Some(runner) = profile.runner_cargo else {
        return Step::new(scope.to_string(), "true", std::iter::empty::<&str>());
    };
    Step::new(
        scope.to_string(),
        "cargo",
        cargo_arguments(scope, verbose, runner.package_e2e),
    )
}

fn cargo_arguments(scope: Scope, verbose: bool, package_e2e: &'static str) -> Vec<&'static str> {
    let mut arguments = vec!["test"];
    match scope {
        Scope::Unit => arguments.extend(["--workspace", "--lib", "--bins"]),
        Scope::E2e => arguments.extend(["-p", package_e2e, "--tests"]),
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

    fn arguments_of(step: &crate::task::Step) -> Vec<&str> {
        step.arguments().iter().map(String::as_str).collect()
    }

    #[test]
    fn cargo_runner_plans_scope_and_verbosity() {
        let profile = TestProfile {
            scope_default: Scope::All,
            runner_cargo: Some(CargoTestProfile {
                package_e2e: "suite-e2e",
            }),
        };
        assert_eq!(
            arguments_of(&test_step(profile, Scope::All, false)),
            ["test", "--workspace"]
        );
        assert_eq!(
            arguments_of(&test_step(profile, Scope::Unit, false)),
            ["test", "--workspace", "--lib", "--bins"]
        );
        assert_eq!(
            arguments_of(&test_step(profile, Scope::E2e, false)),
            ["test", "-p", "suite-e2e", "--tests"]
        );
        assert_eq!(
            arguments_of(&test_step(profile, Scope::E2e, true)),
            ["test", "-p", "suite-e2e", "--tests", "--", "--nocapture"]
        );
        assert!(matches!(test_kind(profile), Kind::Cargo));
    }

    #[test]
    fn steps_are_labeled_by_scope() {
        let profile = TestProfile {
            scope_default: Scope::All,
            runner_cargo: Some(CargoTestProfile {
                package_e2e: "suite-e2e",
            }),
        };
        assert_eq!(test_step(profile, Scope::Unit, false).label(), "unit");
        assert_eq!(test_step(profile, Scope::All, false).label(), "all");
    }

    #[test]
    fn stub_runner_plans_a_noop() {
        let profile = TestProfile {
            scope_default: Scope::Unit,
            runner_cargo: None,
        };
        let step = test_step(profile, Scope::E2e, true);
        assert_eq!(step.program(), "true");
        assert!(step.arguments().is_empty());
        assert!(matches!(test_kind(profile), Kind::Plain));
    }
}
