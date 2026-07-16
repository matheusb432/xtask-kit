//! Template generation.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::run;

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("e2e crate sits one level under the repo root")
        .to_path_buf()
}

/// Generates a template crate.
///
/// # Errors
///
/// Returns an error when generation fails.
pub fn generate(destination: &Path, name: &str) -> Result<PathBuf> {
    let repository_root = repository_root();
    let repository_root = repository_root
        .to_str()
        .context("repository root is not UTF-8")?;
    let destination_text = destination.to_str().context("destination is not UTF-8")?;
    run::run_in(
        destination,
        "cargo",
        &[
            "generate",
            "--path",
            repository_root,
            "template",
            "--name",
            name,
            "--vcs",
            "none",
            "--destination",
            destination_text,
        ],
        &[],
    )?
    .expect_success()
    .context("cargo-generate failed (install with `cargo install cargo-generate`)")?;
    Ok(destination.join(name))
}
