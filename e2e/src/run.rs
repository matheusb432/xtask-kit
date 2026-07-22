//! Captured command execution.

use std::{path::Path, process::Command};

use anyhow::{Context, Result, ensure};

/// Captured command execution.
pub struct CommandExecution {
    pub succeeded: bool,
    pub stdout: String,
    pub stderr: String,
    label: String,
}

impl CommandExecution {
    /// Rejects a failed command.
    ///
    /// # Errors
    ///
    /// Returns captured output when the command failed.
    pub fn expect_success(self) -> Result<Self> {
        ensure!(
            self.succeeded,
            "{} failed\n--- stdout ---\n{}\n--- stderr ---\n{}",
            self.label,
            self.stdout,
            self.stderr
        );
        Ok(self)
    }

    /// Requires a matching `RESULT` line.
    ///
    /// # Errors
    ///
    /// Returns captured output when the line is absent.
    pub fn expect_result(self, scope: &str, status: &str) -> Result<Self> {
        ensure!(
            has_result_line(&self.stdout, scope, status),
            "{}: missing `RESULT scope={scope} status={status}`\n--- stdout ---\n{}\n--- stderr ---\n{}",
            self.label,
            self.stdout,
            self.stderr
        );
        Ok(self)
    }
}

/// Runs a command and captures its output.
///
/// # Errors
///
/// Returns an error when the command cannot be spawned.
pub fn run_in(
    directory: &Path,
    program: &str,
    arguments: &[&str],
    environment: &[(&str, &str)],
) -> Result<CommandExecution> {
    let mut command = Command::new(program);
    command.current_dir(directory).args(arguments);
    for (key, value) in environment {
        command.env(key, value);
    }
    let output = command
        .output()
        .with_context(|| format!("spawning `{program}` (is it installed and on PATH?)"))?;
    Ok(CommandExecution {
        succeeded: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        label: format!("{program} {}", arguments.join(" ")),
    })
}

/// Runs `just` in a host workspace.
///
/// # Errors
///
/// Returns an error when `just` cannot be spawned.
pub fn just(directory: &Path, arguments: &[&str]) -> Result<CommandExecution> {
    run_in(directory, "just", arguments, &[])
}

/// Checks for a matching `RESULT` line; trailing fields (per-step statuses,
/// `log=…`) are allowed after the status token.
#[must_use]
pub fn has_result_line(stdout: &str, scope: &str, status: &str) -> bool {
    let needle = format!("RESULT scope={scope} status={status}");
    stdout.lines().any(|line| {
        line.trim()
            .strip_prefix(&needle)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_result_line_matches_exact_contract_lines() {
        let output = "noise\nRESULT scope=test status=PASS\n";
        assert!(has_result_line(output, "test", "PASS"));
        assert!(!has_result_line(output, "test", "FAIL"));
        assert!(!has_result_line(output, "ship", "PASS"));
    }

    #[test]
    fn has_result_line_rejects_status_prefixes() {
        assert!(!has_result_line(
            "RESULT scope=test status=PASSING\n",
            "test",
            "PASS"
        ));
    }

    #[test]
    fn has_result_line_accepts_trailing_fields() {
        let output = "RESULT scope=test status=PASS all=PASS log=target/xtask/logs/test.log\n";
        assert!(has_result_line(output, "test", "PASS"));
        assert!(!has_result_line(output, "test", "FAIL"));
    }
}
