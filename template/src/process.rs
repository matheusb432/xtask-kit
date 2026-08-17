use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::task::Step;

pub(crate) fn run_step(step: &Step) -> Result<()> {
    let status = Command::new(step.program())
        .args(step.arguments())
        .status()
        .with_context(|| format!("spawning {}", step.label()))?;
    if !status.success() {
        bail!(
            "{} failed (exit {})",
            step.label(),
            status.code().unwrap_or(-1)
        );
    }
    Ok(())
}
