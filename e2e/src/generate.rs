//! Runs cargo-generate against this repo's `template/` exactly as the README documents.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::run;

/// The xtask-kit repo root (this crate lives at `<root>/e2e`).
#[must_use]
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("e2e crate sits one level under the repo root")
        .to_path_buf()
}

/// Generates the template into `<dest>/<name>` — mirroring the documented
/// `cargo generate … template --name <name> --vcs none --destination <dest>` — and returns the
/// generated crate dir.
///
/// # Errors
///
/// Returns an error when cargo-generate is missing or the generation fails.
pub fn generate(dest: &Path, name: &str) -> Result<PathBuf> {
    let root = repo_root();
    let root = root.to_str().context("repo root is not UTF-8")?;
    let dest_str = dest.to_str().context("destination is not UTF-8")?;
    run::run_in(
        dest,
        "cargo",
        &[
            "generate",
            "--path",
            root,
            "template",
            "--name",
            name,
            "--vcs",
            "none",
            "--destination",
            dest_str,
        ],
        &[],
    )?
    .expect_success()
    .context("cargo-generate failed (install with `cargo install cargo-generate`)")?;
    Ok(dest.join(name))
}
