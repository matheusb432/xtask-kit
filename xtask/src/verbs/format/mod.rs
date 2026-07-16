//! Formatting and lint verbs.

use std::path::Path;

use anyhow::{Context, Result, bail};
use clap::Args;

use crate::{
    process::{self, Status},
    task,
    verb::Verb,
};

mod markdown;
mod rust;

#[derive(Args)]
pub(crate) struct FixArguments {
    /// Extra arguments for `cargo clippy --fix`.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub(crate) arguments_extra: Vec<String>,
}

#[derive(Clone, Copy)]
enum FormatMode {
    Write,
    Check,
}

impl FormatMode {
    fn check_argument(self) -> Option<&'static str> {
        match self {
            Self::Write => None,
            Self::Check => Some("--check"),
        }
    }
}

const NIGHTLY_FILE: &str = ".rustfmt-nightly";

const MDFORMAT_FILE: &str = ".mdformat.toml";

pub(crate) fn run() -> Result<()> {
    task::run_all(&format_steps(FormatMode::Write)?)?;
    process::result(Verb::FORMAT, Status::Done);
    Ok(())
}

pub(crate) fn check() -> Result<()> {
    let mut steps = format_steps(FormatMode::Check)?;
    steps.push(rust::clippy_check_step());
    task::check_all(&steps, "run `just fix` / `just fmt`")?;
    process::result(Verb::FORMAT_CHECK, Status::Pass);
    Ok(())
}

pub(crate) fn fix(arguments_extra: &[String]) -> Result<()> {
    task::run_all(&[rust::clippy_fix_step(arguments_extra)])?;
    task::run_all(&format_steps(FormatMode::Write)?)?;
    process::result(Verb::FIX, Status::Done);
    Ok(())
}

fn format_steps(mode: FormatMode) -> Result<Vec<task::Step>> {
    let toolchain = nightly_pin()?;
    let mut steps = rust::format_steps(toolchain.as_deref(), mode);
    steps.extend(rust::source_format_steps(
        toolchain.as_deref(),
        &template_rust_files()?,
        mode,
    ));
    if Path::new(MDFORMAT_FILE).is_file() {
        steps.extend(markdown::format_step(&markdown_files()?, mode));
    }
    Ok(steps)
}

fn nightly_pin() -> Result<Option<String>> {
    if !Path::new(NIGHTLY_FILE).is_file() {
        return Ok(None);
    }
    let contents = std::fs::read_to_string(NIGHTLY_FILE)
        .with_context(|| format!("reading {NIGHTLY_FILE} (run from the repo root)"))?;
    parse_nightly_pin(&contents).map(Some)
}

fn parse_nightly_pin(contents: &str) -> Result<String> {
    let toolchain = contents.trim();
    if toolchain.is_empty() {
        bail!(
            "{NIGHTLY_FILE} is empty; write a toolchain name (e.g. nightly-2025-11-01) or remove the file"
        );
    }
    Ok(toolchain.to_string())
}

fn markdown_files() -> Result<Vec<String>> {
    let output = process::capture(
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
            ":!AGENTS.md",
            ":!README.md",
        ],
    )?;
    Ok(paths_from_null_separated(&output))
}

fn template_rust_files() -> Result<Vec<String>> {
    let output = process::capture(
        "git ls-files",
        "git",
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            "template/**/*.rs",
        ],
    )?;
    Ok(paths_from_null_separated(&output))
}

fn paths_from_null_separated(output: &str) -> Vec<String> {
    output
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nightly_pin_trims_the_toolchain_name() {
        assert_eq!(
            parse_nightly_pin("  nightly-2025-11-01\n").unwrap(),
            "nightly-2025-11-01"
        );
    }

    #[test]
    fn blank_nightly_marker_is_rejected() {
        assert!(parse_nightly_pin("").is_err());
        assert!(parse_nightly_pin("   \n\t").is_err());
    }
}
