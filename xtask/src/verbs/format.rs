//! Formatting verbs.

use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::{
    process::{self, Status},
    task,
    verb::Verb,
};

mod markdown;
mod rust;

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

const RUMDL_FILE: &str = ".rumdl.toml";
const MARKDOWN_NAMES_EXCLUDED: &[&str] = &["AGENTS.md", "development tooling.md", "README.md"];
const SOURCE_DIRECTORY_EXTRA: &str = "template";
const SOURCE_PATTERNS_EXTRA: &[&str] = &["template/**/*.rs"];

pub(crate) fn run() -> Result<()> {
    task::run_all(write_steps()?)?;
    process::result(Verb::FORMAT, Status::Done);
    Ok(())
}

pub(crate) fn check() -> Result<()> {
    task::check_all(check_steps()?)?;
    process::result(Verb::FORMAT_CHECK, Status::Pass);
    Ok(())
}

pub(super) fn write_steps() -> Result<Vec<task::Step>> {
    format_steps(FormatMode::Write)
}

pub(super) fn check_steps() -> Result<Vec<task::Step>> {
    format_steps(FormatMode::Check)
}

fn format_steps(mode: FormatMode) -> Result<Vec<task::Step>> {
    let toolchain = nightly_pin()?;
    let mut steps = rust::format_steps(toolchain.as_deref(), mode);
    steps.extend(rust::source_format_steps(
        toolchain.as_deref(),
        &source_files_extra(SOURCE_DIRECTORY_EXTRA, SOURCE_PATTERNS_EXTRA)?,
        mode,
    ));
    if Path::new(RUMDL_FILE).is_file() {
        steps.extend(markdown::format_step(
            &markdown_files(MARKDOWN_NAMES_EXCLUDED)?,
            mode,
        ));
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

fn markdown_files(names_excluded: &[&str]) -> Result<Vec<String>> {
    Ok(exclude_file_names(git_files(&["*.md"])?, names_excluded))
}

fn source_files_extra(directory: &str, patterns: &[&str]) -> Result<Vec<String>> {
    if !Path::new(directory).is_dir() || patterns.is_empty() {
        return Ok(Vec::new());
    }
    git_files(patterns)
}

fn git_files(patterns: &[&str]) -> Result<Vec<String>> {
    let arguments = [
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
        "--",
    ]
    .into_iter()
    .chain(patterns.iter().copied())
    .collect::<Vec<_>>();
    let output = process::capture("git ls-files", "git", &arguments)?;
    Ok(paths_from_null_separated(&output)
        .into_iter()
        .filter(|path| Path::new(path).is_file())
        .collect())
}

fn exclude_file_names(files: Vec<String>, names_excluded: &[&str]) -> Vec<String> {
    files
        .into_iter()
        .filter(|path| {
            Path::new(path)
                .file_name()
                .is_none_or(|name| !names_excluded.iter().any(|excluded| name == *excluded))
        })
        .collect()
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

    #[test]
    fn excluded_markdown_names_are_removed() {
        let files = vec![
            "README.md".to_string(),
            "docs/README.md".to_string(),
            "development tooling.md".to_string(),
            "docs/notes.md".to_string(),
        ];
        assert_eq!(
            exclude_file_names(files, &["README.md", "development tooling.md"]),
            ["docs/notes.md"]
        );
    }
}
