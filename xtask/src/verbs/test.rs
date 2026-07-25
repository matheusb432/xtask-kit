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
    /// Summary-row label for the unit gate (the module under test).
    pub(crate) label_unit: &'static str,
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

/// Gate scope of the e2e category; names its summary block and log file.
const SCOPE_E2E: &str = "e2e";
const SCOPE_ALL: &str = "all";

pub(crate) fn run(scope: Scope, verbose: bool) -> Result<()> {
    let profile = project::TEST;
    let (gate_scope, plans) = plans(scope, profile, verbose);
    let jobs = plans
        .into_iter()
        .map(|(step, kind)| Job::new(step, kind))
        .collect::<Vec<_>>();
    gate::run(gate_scope, &jobs, verbose)
}

fn plans(scope: Scope, profile: TestProfile, verbose: bool) -> (&'static str, Vec<(Step, Kind)>) {
    match scope {
        Scope::Unit => (Verb::TEST.as_str(), vec![unit_plan(profile, verbose)]),
        Scope::E2e => (SCOPE_E2E, vec![e2e_plan(profile, verbose)]),
        Scope::All => (
            SCOPE_ALL,
            vec![unit_plan(profile, verbose), e2e_plan(profile, verbose)],
        ),
    }
}

fn unit_plan(profile: TestProfile, verbose: bool) -> (Step, Kind) {
    let Some(runner) = profile.runner_cargo else {
        return stub_plan("unit");
    };
    cargo_plan(
        runner.label_unit,
        ["--workspace", "--exclude", runner.package_e2e],
        verbose,
    )
}

fn e2e_plan(profile: TestProfile, verbose: bool) -> (Step, Kind) {
    let Some(runner) = profile.runner_cargo else {
        return stub_plan(SCOPE_E2E);
    };
    cargo_plan(SCOPE_E2E, ["-p", runner.package_e2e], verbose)
}

fn cargo_plan(
    label: &'static str,
    selection: impl IntoIterator<Item = &'static str>,
    verbose: bool,
) -> (Step, Kind) {
    let mut arguments = vec!["test"];
    arguments.extend(selection);
    if verbose {
        arguments.extend(["--", "--nocapture"]);
    }
    (Step::new(label, "cargo", arguments), Kind::Cargo)
}

fn stub_plan(label: &'static str) -> (Step, Kind) {
    (
        Step::new(label, "true", std::iter::empty::<&str>()),
        Kind::Plain,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cargo_profile() -> TestProfile {
        TestProfile {
            scope_default: Scope::Unit,
            runner_cargo: Some(CargoTestProfile {
                label_unit: "suite",
                package_e2e: "suite-e2e",
            }),
        }
    }

    fn arguments_of(step: &Step) -> Vec<&str> {
        step.arguments().iter().map(String::as_str).collect()
    }

    #[test]
    fn unit_plan_excludes_the_e2e_package_and_is_labeled_by_module() {
        let (step, kind) = unit_plan(cargo_profile(), false);
        assert_eq!(step.label(), "suite");
        assert_eq!(
            arguments_of(&step),
            ["test", "--workspace", "--exclude", "suite-e2e"]
        );
        assert!(matches!(kind, Kind::Cargo));
    }

    #[test]
    fn e2e_plan_targets_the_e2e_package() {
        let (step, kind) = e2e_plan(cargo_profile(), false);
        assert_eq!(step.label(), "e2e");
        assert_eq!(arguments_of(&step), ["test", "-p", "suite-e2e"]);
        assert!(matches!(kind, Kind::Cargo));
    }

    #[test]
    fn all_scope_uses_one_ordered_plan() {
        let (scope, plans) = plans(Scope::All, cargo_profile(), false);
        let labels = plans
            .iter()
            .map(|(step, _)| step.label())
            .collect::<Vec<_>>();

        assert_eq!(scope, "all");
        assert_eq!(labels, ["suite", "e2e"]);
    }

    #[test]
    fn verbose_plans_disable_test_capture() {
        let (step, _) = e2e_plan(cargo_profile(), true);
        assert_eq!(
            arguments_of(&step),
            ["test", "-p", "suite-e2e", "--", "--nocapture"]
        );
    }

    #[test]
    fn stub_runner_plans_a_noop() {
        let profile = TestProfile {
            scope_default: Scope::Unit,
            runner_cargo: None,
        };
        let (step, kind) = unit_plan(profile, false);
        assert_eq!(step.program(), "true");
        assert!(step.arguments().is_empty());
        assert!(matches!(kind, Kind::Plain));
        let (step, _) = e2e_plan(profile, true);
        assert_eq!(step.program(), "true");
    }
}
