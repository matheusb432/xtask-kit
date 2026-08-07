//! Command plans and execution.

use anyhow::{Result, bail};

use crate::process;

pub(crate) struct Step {
    label: String,
    program: String,
    arguments: Vec<String>,
}

impl Step {
    pub(crate) fn new(
        label: impl Into<String>,
        program: impl Into<String>,
        arguments: impl IntoIterator<Item: Into<String>>,
    ) -> Self {
        Self {
            label: label.into(),
            program: program.into(),
            arguments: arguments.into_iter().map(Into::into).collect(),
        }
    }

    pub(crate) fn with_arguments(
        mut self,
        arguments_extra: impl IntoIterator<Item: Into<String>>,
    ) -> Self {
        self.arguments
            .extend(arguments_extra.into_iter().map(Into::into));
        self
    }

    pub(crate) fn label(&self) -> &str {
        &self.label
    }

    pub(crate) fn program(&self) -> &str {
        &self.program
    }

    pub(crate) fn arguments(&self) -> &[String] {
        &self.arguments
    }
}

/// Runs steps in order, stopping at the first failure.
///
/// ```no_run
/// task::run_all([
///     Step::new("generate", "cargo", ["run", "-p", "generator"]),
///     Step::new("format", "cargo", ["fmt", "--all"]),
/// ])?;
/// ```
pub(crate) fn run_all(steps: impl IntoIterator<Item = Step>) -> Result<()> {
    for step in steps {
        process::run_step(&step)?;
    }
    Ok(())
}

/// Runs every check and reports all failed steps.
///
/// ```no_run
/// task::check_all(
///     format::check_steps()?
///         .into_iter()
///         .chain([lint::check_step()])
///         .chain(ast_grep::check_step()),
///     "run `just fix` / `just fmt`",
/// )?;
/// ```
pub(crate) fn check_all(steps: impl IntoIterator<Item = Step>, remediation: &str) -> Result<()> {
    let mut failed = Vec::new();
    for step in steps {
        if !process::step_succeeds(&step)? {
            failed.push(step.label);
        }
    }

    if failed.is_empty() {
        Ok(())
    } else {
        bail!("check failed in:\n  {}\n{remediation}", failed.join("\n  "))
    }
}
