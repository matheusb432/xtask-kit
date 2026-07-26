//! Template generation.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::run;

fn template_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("e2e crate sits one level under the repo root")
        .join("template")
}

/// Generates a template crate.
///
/// # Errors
///
/// Returns an error when generation fails.
pub fn generate(destination: &Path, name: &str) -> Result<PathBuf> {
    let template_directory = template_directory();
    let template_directory = template_directory
        .to_str()
        .context("template directory is not UTF-8")?;
    let destination_text = destination.to_str().context("destination is not UTF-8")?;
    run::run_in(
        destination,
        "cargo",
        &[
            "generate",
            "--path",
            template_directory,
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
