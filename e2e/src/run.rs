//! Captured child-process runs and `RESULT scope=… status=…` contract assertions.

use std::{path::Path, process::Command};

use anyhow::{Context, Result, ensure};

/// A finished child process with captured output, ready for assertions.
pub struct Exec {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    label: String,
}

impl Exec {
    /// Errors with the full captured output when the child failed — a broken box must be
    /// diagnosable from the test failure alone.
    ///
    /// # Errors
    ///
    /// Returns an error carrying stdout + stderr when the child exited non-zero.
    pub fn expect_success(self) -> Result<Self> {
        ensure!(
            self.success,
            "{} failed\n--- stdout ---\n{}\n--- stderr ---\n{}",
            self.label,
            self.stdout,
            self.stderr
        );
        Ok(self)
    }

    /// Asserts stdout carries the `RESULT scope=<scope> status=<status>` contract line.
    ///
    /// # Errors
    ///
    /// Returns an error carrying stdout + stderr when the line is absent.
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

/// Runs `program args…` in `dir` with extra child env vars, capturing output. A non-zero exit
/// is data for the caller's assertion, not an error.
///
/// # Errors
///
/// Returns an error only when the child cannot be spawned.
pub fn run_in(dir: &Path, program: &str, args: &[&str], envs: &[(&str, &str)]) -> Result<Exec> {
    let mut cmd = Command::new(program);
    cmd.current_dir(dir).args(args);
    for (key, value) in envs {
        cmd.env(key, value);
    }
    let out = cmd
        .output()
        .with_context(|| format!("spawning `{program}` (is it installed and on PATH?)"))?;
    Ok(Exec {
        success: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        label: format!("{program} {}", args.join(" ")),
    })
}

/// Runs `just args…` in `dir` — the host-repo journeys' entrypoint.
///
/// # Errors
///
/// Returns an error only when `just` cannot be spawned.
pub fn just(dir: &Path, args: &[&str]) -> Result<Exec> {
    run_in(dir, "just", args, &[])
}

/// Whether `stdout` carries a `RESULT scope=… status=…` contract line (extra trailing fields
/// like `step=…` are allowed).
#[must_use]
pub fn has_result_line(stdout: &str, scope: &str, status: &str) -> bool {
    let needle = format!("RESULT scope={scope} status={status}");
    stdout.lines().any(|line| line.trim().starts_with(&needle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_result_line_matches_exact_contract_lines() {
        let out = "noise\nRESULT scope=test status=PASS\n";
        assert!(has_result_line(out, "test", "PASS"));
        assert!(!has_result_line(out, "test", "FAIL"));
        assert!(!has_result_line(out, "ship", "PASS"));
    }

    #[test]
    fn run_in_captures_output_and_exit() {
        let dir = std::env::temp_dir();
        let ok = run_in(&dir, "sh", &["-c", "echo hi"], &[]).unwrap();
        assert!(ok.success);
        assert_eq!(ok.stdout.trim(), "hi");

        let bad = run_in(&dir, "sh", &["-c", "exit 3"], &[]).unwrap();
        assert!(!bad.success);
        assert!(bad.expect_success().is_err());
    }

    #[test]
    fn run_in_injects_child_env() {
        let dir = std::env::temp_dir();
        let out = run_in(
            &dir,
            "sh",
            &["-c", "echo $E2E_PROBE"],
            &[("E2E_PROBE", "42")],
        )
        .unwrap();
        assert_eq!(out.stdout.trim(), "42");
    }
}
