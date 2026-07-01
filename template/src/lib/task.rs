//! Reusable labeled task steps and runner orchestration.
//!
//! Modules describe work as [`Step`] values and provide a [`StepRunner`] implementation for the
//! host. The orchestration here decides ordering, aggregation, and failure messages without knowing
//! whether a step came from formatting, testing, publishing, or another automation verb.

use anyhow::{Result, bail};

/// A single tool invocation: a labeled program plus argv, ready for a runner adapter.
///
/// The `label` is what surfaces in error and drift messages, so it names the unit of work
/// (`rustfmt:workspace`, `mdformat`, `clippy`) rather than the raw command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    label: String,
    program: String,
    args: Vec<String>,
}

impl Step {
    /// Creates a step from a label, a program, and its already-owned arguments.
    pub(crate) fn new(
        label: impl Into<String>,
        program: impl Into<String>,
        args: Vec<String>,
    ) -> Self {
        Self {
            label: label.into(),
            program: program.into(),
            args,
        }
    }

    pub(crate) fn label(&self) -> &str {
        &self.label
    }

    pub(crate) fn program(&self) -> &str {
        &self.program
    }

    #[cfg(test)]
    pub(crate) fn args(&self) -> &[String] {
        &self.args
    }

    pub(crate) fn argv_refs(&self) -> Vec<&str> {
        self.args.iter().map(String::as_str).collect()
    }
}

/// Port used by task orchestration to execute command-plan steps.
pub(crate) trait StepRunner {
    /// Runs a step, treating a non-zero exit as an error.
    fn run(&self, step: &Step) -> Result<()>;

    /// Runs a step and reports whether it succeeded. Non-zero exits are data for check gates.
    fn succeeds(&self, step: &Step) -> Result<bool>;
}

/// Runs steps in order, stopping at the first hard failure.
///
/// # Errors
///
/// Returns the runner error for the first failed step.
pub(crate) fn run_all(runner: &impl StepRunner, steps: &[Step]) -> Result<()> {
    for step in steps {
        runner.run(step)?;
    }
    Ok(())
}

/// Runs all check steps and reports every step that failed.
///
/// # Errors
///
/// Returns an aggregate error when at least one step exits non-zero, or the runner error when a
/// step cannot be spawned.
pub(crate) fn check_all(runner: &impl StepRunner, steps: &[Step], remediation: &str) -> Result<()> {
    let failed = failed_labels(runner, steps)?;
    if !failed.is_empty() {
        bail!("check failed in: {} — {remediation}", failed.join(", "));
    }
    Ok(())
}

fn failed_labels(runner: &impl StepRunner, steps: &[Step]) -> Result<Vec<String>> {
    let mut failed = Vec::new();
    for step in steps {
        if !runner.succeeds(step)? {
            failed.push(step.label.clone());
        }
    }
    Ok(failed)
}

/// Owns a slice of string literals as a `Vec<String>` argv.
pub(crate) fn owned(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| (*p).to_string()).collect()
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::HashSet};

    use super::*;

    #[derive(Default)]
    struct FakeRunner {
        failing: HashSet<String>,
        calls: RefCell<Vec<String>>,
    }

    impl FakeRunner {
        fn failing(labels: &[&str]) -> Self {
            Self {
                failing: labels.iter().map(|label| (*label).to_string()).collect(),
                calls: RefCell::new(Vec::new()),
            }
        }

        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
    }

    impl StepRunner for FakeRunner {
        fn run(&self, step: &Step) -> Result<()> {
            self.calls.borrow_mut().push(step.label().to_string());
            Ok(())
        }

        fn succeeds(&self, step: &Step) -> Result<bool> {
            self.calls.borrow_mut().push(step.label().to_string());
            Ok(!self.failing.contains(step.label()))
        }
    }

    fn step(label: &str) -> Step {
        Step::new(label, "tool", Vec::new())
    }

    #[test]
    fn run_all_uses_the_runner_in_order() {
        let runner = FakeRunner::default();
        run_all(&runner, &[step("first"), step("second")]).unwrap();
        assert_eq!(runner.calls(), ["first", "second"]);
    }

    #[test]
    fn check_all_aggregates_all_failed_steps() {
        let runner = FakeRunner::failing(&["fmt", "lint"]);
        let err = check_all(
            &runner,
            &[step("fmt"), step("docs"), step("lint")],
            "repair it",
        )
        .unwrap_err();

        assert_eq!(runner.calls(), ["fmt", "docs", "lint"]);
        assert_eq!(err.to_string(), "check failed in: fmt, lint — repair it");
    }
}
