//! Command plans and execution.

use anyhow::{Result, bail};

use crate::process;

/// A labeled child-process invocation.
pub struct Step {
    label: String,
    program: String,
    arguments: Vec<String>,
}

impl Step {
    pub fn new(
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
/// ```
/// use xtask::task::{Step, run_all};
///
/// # fn main() -> anyhow::Result<()> {
/// run_all([Step::new("compiler", "rustc", ["--version"])])?;
/// # Ok(())
/// # }
/// ```
pub fn run_all(steps: impl IntoIterator<Item = Step>) -> Result<()> {
    for step in steps {
        process::run_step(&step)?;
    }
    Ok(())
}

/// Runs every check and reports all failed steps.
///
/// ```
/// use xtask::task::{Step, check_all};
///
/// # fn main() -> anyhow::Result<()> {
/// let optional_check: Option<Step> = None;
/// let checks = [Step::new("compiler", "rustc", ["--version"])]
///     .into_iter()
///     .chain(optional_check);
/// check_all(checks)?;
/// # Ok(())
/// # }
/// ```
pub fn check_all(steps: impl IntoIterator<Item = Step>) -> Result<()> {
    let mut failed = Vec::new();
    for step in steps {
        if !process::step_succeeds(&step)? {
            failed.push(step.label);
        }
    }

    if failed.is_empty() {
        Ok(())
    } else {
        bail!("check failed in:\n  {}", failed.join("\n  "))
    }
}
