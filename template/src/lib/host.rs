//! Reusable host adapters for filesystem reads and child process execution.

use anyhow::{Context, Result};

use crate::{
    proc,
    shared::task::{Step, StepRunner},
};

/// Production runner adapter backed by `std::process::Command` through [`crate::proc`].
pub(crate) struct ProcessRunner;

impl StepRunner for ProcessRunner {
    fn run(&self, step: &Step) -> Result<()> {
        let args = step.argv_refs();
        proc::run(step.label(), step.program(), &args)
    }

    fn succeeds(&self, step: &Step) -> Result<bool> {
        let args = step.argv_refs();
        proc::succeeds(step.program(), &args).with_context(|| format!("spawning {}", step.label()))
    }
}

/// Reads a repo-root-relative marker file and returns its trimmed contents.
///
/// # Errors
///
/// Returns an error if the file is missing or unreadable.
pub(crate) fn read_trimmed(path: &str) -> Result<String> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("reading {path} (run from the repo root)"))?;
    Ok(raw.trim().to_string())
}

/// Tracked + untracked-but-not-ignored Markdown files, NUL-split (so gitignored files — vendored
/// skills, plans, build dirs — are never returned). Empty when the repo has no Markdown.
///
/// # Errors
///
/// Returns an error if `git` cannot be spawned or exits non-zero.
pub(crate) fn git_markdown_files() -> Result<Vec<String>> {
    let out = proc::capture(
        "git ls-files",
        "git",
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            "*.md",
        ],
    )?;
    Ok(out
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect())
}
