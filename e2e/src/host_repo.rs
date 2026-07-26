//! Generated host workspace support.

use std::{fs, path::Path};

use anyhow::{Context, Result};
use tempfile::TempDir;

use crate::generate;

const ROOT_MANIFEST: &str = include_str!("../../Cargo.toml");
const WORKSPACE_POLICY_HEADER: &str = "[workspace.package]";

fn host_workspace_manifest(root_manifest: &str, name: &str) -> Result<String> {
    let policy_offset = root_manifest
        .find(WORKSPACE_POLICY_HEADER)
        .context("root manifest has no workspace package policy")?;
    Ok(format!(
        "[workspace]\nresolver = \"3\"\nmembers = [\"app\", \"{name}\"]\n\n{}",
        &root_manifest[policy_offset..]
    ))
}

/// A generated host workspace.
pub struct HostRepo {
    dir: TempDir,
}

impl HostRepo {
    /// Builds a host workspace.
    ///
    /// # Errors
    ///
    /// Returns an error when generation or a write fails.
    pub fn scaffold(name: &str) -> Result<Self> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();

        fs::write(
            root.join("Cargo.toml"),
            host_workspace_manifest(ROOT_MANIFEST, name)?,
        )?;
        fs::create_dir_all(root.join("app/src"))?;
        fs::write(
            root.join("app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition.workspace = true\n",
        )?;
        fs::write(
            root.join("app/src/main.rs"),
            "fn main() {\n    println!(\"app serving (simulated)\");\n}\n",
        )?;

        let crate_directory = generate::generate(root, name)?;

        let snippet = fs::read_to_string(crate_directory.join("justfile.snippet"))?;
        fs::write(
            root.join("justfile"),
            format!("set shell := [\"bash\", \"-eu\", \"-o\", \"pipefail\", \"-c\"]\n\n{snippet}"),
        )?;
        let gitignore = fs::read_to_string(crate_directory.join("gitignore.snippet"))?;
        fs::write(root.join(".gitignore"), gitignore)?;

        Ok(Self { dir: directory })
    }

    /// Returns the workspace root.
    #[must_use]
    pub fn root(&self) -> &Path {
        self.dir.path()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_workspace_manifest_preserves_canonical_policy() {
        let root_manifest = "[workspace]\nmembers = [\"old\"]\n\n[workspace.package]\nedition = \"2024\"\nrust-version = \"1.97\"\n\n[workspace.dependencies]\nanyhow = \"1.0.103\"\n";
        assert_eq!(
            host_workspace_manifest(root_manifest, "xtask").unwrap(),
            "[workspace]\nresolver = \"3\"\nmembers = [\"app\", \"xtask\"]\n\n[workspace.package]\nedition = \"2024\"\nrust-version = \"1.97\"\n\n[workspace.dependencies]\nanyhow = \"1.0.103\"\n"
        );
    }
}
