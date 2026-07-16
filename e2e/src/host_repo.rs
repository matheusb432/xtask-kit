//! Generated host workspace support.

use std::{fs, path::Path};

use anyhow::{Result, ensure};
use tempfile::TempDir;

use crate::generate;

const UP_STUB_MARKER: &str = r#"    process::run(Verb::UP.as_str(), "true", &[])?;"#;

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
            format!("[workspace]\nresolver = \"3\"\nmembers = [\"app\", \"{name}\"]\n"),
        )?;
        fs::create_dir_all(root.join("app/src"))?;
        fs::write(
            root.join("app/Cargo.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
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
