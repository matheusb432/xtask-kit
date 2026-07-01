//! The `fmt`, `fmt-check`, and `fix` verbs — this repo's formatting + lint automation skeleton.
//!
//! This module is the composition root for the formatting workflow. Stack-specific adapters build
//! command plans (`rustfmt`, `clippy`, `mdformat`); the shared task runner executes those plans
//! through a small runner port. Adapting the harness to another stack should usually mean swapping
//! the plan adapters, not rewriting the check/fix orchestration.

use std::path::Path;

use anyhow::Result;

use crate::{
    proc,
    shared::{host, task},
};

mod markdown;
mod rust;
mod rust_sources;

/// Whether a formatter run rewrites files or only verifies they are already formatted.
///
/// Modeled as a type rather than a `bool` so each call site reads as its intent (`FmtMode::Check`,
/// not `true`) and an invalid third state cannot exist.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum FmtMode {
    /// Rewrite files in place.
    Write,
    /// Verify only; a would-be change is reported as drift, never written.
    Check,
}

/// Marker file pinning the nightly toolchain rustfmt runs under (nightly-only knobs, stable
/// builds).
const NIGHTLY_FILE: &str = ".rustfmt-nightly";

/// Optional directory of scaffold/template Rust files, often excluded from the cargo workspace, so
/// rustfmt may not reach them via `--all` — formatted file-by-file when present.
const TEMPLATES_DIR: &str = "templates";

/// Shared rustfmt config (nightly-only keys), passed explicitly when formatting `templates/`.
const RUSTFMT_CONFIG: &str = "rustfmt.toml";

/// The mdformat plugin set, kept in lockstep with `.mdformat.toml` (gfm: tables/alerts; wikilink
/// preserves `[[links]]`). No math plugin: backslash-LaTeX is escaped — swap this adapter for
/// content that needs real LaTeX.
const MDFORMAT_WITHS: &[&str] = &[
    "mdformat-gfm",
    "mdformat-gfm-alerts",
    "mdformat-wikilink",
    "mdformat-frontmatter",
];

/// Applies every formatter in place (rustfmt over the workspace + `templates/`, then mdformat).
///
/// # Errors
///
/// Returns an error if [`NIGHTLY_FILE`] cannot be read, `templates/` cannot be scanned, or any
/// formatter fails.
pub(crate) fn fmt() -> Result<()> {
    let steps = format_steps(FmtMode::Write)?;
    task::run_all(&host::ProcessRunner, &steps)?;
    proc::result("fmt", "DONE");
    Ok(())
}

/// Verifies formatting and runs the linter, writing nothing.
///
/// Every step runs even after one fails, so a single invocation reports *all* offenders. Formatter
/// `--check` steps fail on drift; the clippy step runs at its configured lint level (warn) so it
/// surfaces lint without failing the gate until those lints are promoted to deny.
///
/// # Errors
///
/// Returns an error listing the failed steps when a formatter would change a file (or clippy hits a
/// hard error), if [`NIGHTLY_FILE`] cannot be read, or if a tool cannot be spawned.
pub(crate) fn fmt_check() -> Result<()> {
    let mut steps = format_steps(FmtMode::Check)?;
    steps.push(rust::clippy_check_step());

    task::check_all(&host::ProcessRunner, &steps, "run `just fix` / `just fmt`")?;
    proc::result("fmt-check", "PASS");
    Ok(())
}

/// Applies every available autofix: clippy's machine-applicable fixes, then the formatters.
///
/// Clippy runs first (`cargo clippy --fix` over the workspace); the formatters run afterwards to
/// normalize whatever clippy rewrote. `extra` is forwarded verbatim to clippy (e.g. `-- -W
/// clippy::nursery`).
///
/// # Errors
///
/// Returns an error if clippy fails, [`NIGHTLY_FILE`] cannot be read, or a formatter fails.
pub(crate) fn fix(extra: &[String]) -> Result<()> {
    task::run_all(&host::ProcessRunner, &[rust::clippy_fix_step(extra)])?;
    let steps = format_steps(FmtMode::Write)?;
    task::run_all(&host::ProcessRunner, &steps)?;
    proc::result("fix", "DONE");
    Ok(())
}

/// Builds the ordered formatter steps for `mode`: rustfmt (workspace + templates), then
/// git-ls-files-driven mdformat.
///
/// # Errors
///
/// Returns an error if [`NIGHTLY_FILE`] cannot be read, `templates/` cannot be scanned for Rust
/// files, or `git ls-files` cannot be run.
fn format_steps(mode: FmtMode) -> Result<Vec<task::Step>> {
    let toolchain = host::read_trimmed(NIGHTLY_FILE)?;
    let templates = rust_sources::rust_files(Path::new(TEMPLATES_DIR))?;
    let mut steps = rust::format_steps(
        rust::RustfmtConfig {
            toolchain: &toolchain,
            template_files: &templates,
            config_path: RUSTFMT_CONFIG,
        },
        mode,
    );
    let md_files = host::git_markdown_files()?;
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
