//! Generated host workspace support.

use std::{fs, path::Path};

use anyhow::{Context, Result, ensure};
use tempfile::TempDir;

use crate::generate;

const ROOT_MANIFEST: &str = include_str!("../../Cargo.toml");
const WORKSPACE_POLICY_HEADER: &str = "[workspace.package]";

const UP_STUB_MARKER: &str = r#"    process::run(Verb::UP.as_str(), "true", &[])?;"#;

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
    name: String,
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

        Ok(Self {
            dir: directory,
            name: name.to_string(),
        })
    }

    /// Returns the workspace root.
    #[must_use]
    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    /// Replaces the `up` stub with the test app.
    ///
    /// # Errors
    ///
    /// Returns an error when the stub changed or the file cannot be written.
    pub fn wire_up_to_application(&self) -> Result<()> {
        let path = self.dir.path().join(&self.name).join("src/verbs/up.rs");
        let source = fs::read_to_string(&path)?;
        ensure!(
            source.contains(UP_STUB_MARKER),
            "up stub marker not found in {} — template drifted",
            path.display()
        );
        let patched = source.replace(
            UP_STUB_MARKER,
            r#"    process::run(Verb::UP.as_str(), "cargo", &["run", "--quiet", "-p", "app"])?;"#,
        );
        fs::write(path, patched)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_workspace_manifest_preserves_canonical_policy() {
        let root_manifest = "[workspace]\nmembers = [\"old\"]\n\n[workspace.package]\nedition = \"2024\"\n\n[workspace.dependencies]\nanyhow = \"1\"\n";
        assert_eq!(
            host_workspace_manifest(root_manifest, "xtask").unwrap(),
            "[workspace]\nresolver = \"3\"\nmembers = [\"app\", \"xtask\"]\n\n[workspace.package]\nedition = \"2024\"\n\n[workspace.dependencies]\nanyhow = \"1\"\n"
        );
    }
}
