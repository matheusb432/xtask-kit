//! The `fmt`, `fmt-check`, and `fix` verbs — formatting + lint automation.
//!
//! Stack-specific adapters build command plans (`rustfmt`, `clippy`, `mdformat`); the shared
//! task runner executes them. Adapting to another stack means swapping the plan adapters,
//! not rewriting the check/fix orchestration.

use std::path::Path;

use anyhow::{Context, Result};
use clap::Args;

use crate::{
    proc::{self, ProcessRunner, Status},
    task,
};

mod markdown;
mod rust;
mod rust_sources;

/// Extra args for the `fix` verb, forwarded verbatim to `cargo clippy --fix`.
#[derive(Args)]
pub(crate) struct FixArgs {
    /// e.g. `-- -W clippy::pedantic`
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub(crate) args: Vec<String>,
}

/// Whether a formatter run rewrites files or only reports drift.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FmtMode {
    Write,
    Check,
}

impl FmtMode {
    /// The `--check` flag when verifying, `None` when writing.
    fn check_flag(self) -> Option<&'static str> {
        (self == Self::Check).then_some("--check")
    }
}

/// Marker file pinning the nightly toolchain rustfmt runs under.
const NIGHTLY_FILE: &str = ".rustfmt-nightly";

/// Optional directory of scaffold/template Rust files outside the cargo workspace,
/// formatted file-by-file when present.
const TEMPLATES_DIR: &str = "templates";

/// Shared rustfmt config (nightly-only keys), passed explicitly when formatting `templates/`.
const RUSTFMT_CONFIG: &str = "rustfmt.toml";

/// The mdformat plugin set, kept in lockstep with `.mdformat.toml`.
const MDFORMAT_WITHS: &[&str] = &[
    "mdformat-gfm",
    "mdformat-gfm-alerts",
    "mdformat-wikilink",
    "mdformat-frontmatter",
];

/// Applies every formatter in place.
pub(crate) fn fmt() -> Result<()> {
    task::run_all(&ProcessRunner, &format_steps(FmtMode::Write)?)?;
    proc::result("fmt", Status::Done);
    Ok(())
}

/// Verifies formatting and lints without writing. Every step runs even after one fails,
/// so a single invocation reports all offenders.
pub(crate) fn fmt_check() -> Result<()> {
    let mut steps = format_steps(FmtMode::Check)?;
    steps.push(rust::clippy_check_step());
    task::check_all(&ProcessRunner, &steps, "run `just fix` / `just fmt`")?;
    proc::result("fmt-check", Status::Pass);
    Ok(())
}

/// Applies clippy's machine-applicable fixes, then reformats whatever clippy rewrote.
/// `extra` is forwarded verbatim to clippy (e.g. `-- -W clippy::nursery`).
pub(crate) fn fix(extra: &[String]) -> Result<()> {
    task::run_all(&ProcessRunner, &[rust::clippy_fix_step(extra)])?;
    task::run_all(&ProcessRunner, &format_steps(FmtMode::Write)?)?;
    proc::result("fix", Status::Done);
    Ok(())
}

/// Gathers repo state and builds the ordered formatter plan for `mode`.
fn format_steps(mode: FmtMode) -> Result<Vec<task::Step>> {
    let toolchain = read_trimmed(NIGHTLY_FILE)?;
    let templates = rust_sources::rust_files(Path::new(TEMPLATES_DIR))?;
    let mut steps = rust::format_steps(
        rust::RustfmtConfig {
            toolchain: &toolchain,
            template_files: &templates,
            config_path: RUSTFMT_CONFIG,
        },
        mode,
    );
    let md_files = markdown_files()?;
    if let Some(step) = markdown::format_step(
        markdown::MarkdownConfig {
            plugins: MDFORMAT_WITHS,
            files: &md_files,
        },
        mode,
    ) {
        steps.push(step);
    }
    Ok(steps)
}

/// Reads a repo-root-relative marker file, trimmed.
fn read_trimmed(path: &str) -> Result<String> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("reading {path} (run from the repo root)"))?;
    Ok(raw.trim().to_string())
}

/// Tracked + untracked-but-not-ignored Markdown files (NUL-split `git ls-files`), so
/// gitignored files are never formatted.
fn markdown_files() -> Result<Vec<String>> {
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
