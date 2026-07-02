//! Scaffolds a minimal host repo and wires the generated harness into it byte-for-byte the way
//! the READMEs document: workspace member + `justfile.snippet` paste. Anything this scaffolder
//! must do beyond the documented steps is a devex gap — fix the docs, not this file.

use std::fs;
use std::path::Path;

use anyhow::{Result, ensure};
use tempfile::TempDir;

use crate::generate;

/// The exact stub line the template README tells users to replace to wire `up` to their app.
/// Kept in lockstep with `template/src/main.rs` — a mismatch fails the journey loudly.
const UP_STUB_MARKER: &str = r#"    proc::run("up", "true", &[])?;"#;

/// A scaffolded host repo with the harness generated at `tools/<name>` and wired in.
pub struct HostRepo {
    dir: TempDir,
    name: String,
}

impl HostRepo {
    /// Builds the host: an `app` bin crate, a workspace `Cargo.toml`, the harness generated
    /// under `tools/`, and a justfile whose recipes are the pasted (already-expanded) snippet.
    ///
    /// # Errors
    ///
    /// Returns an error when generation or any scaffold write fails.
    pub fn scaffold(name: &str) -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();

        fs::write(
            root.join("Cargo.toml"),
            format!("[workspace]\nresolver = \"3\"\nmembers = [\"app\", \"tools/{name}\"]\n"),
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

        let tools = root.join("tools");
        fs::create_dir_all(&tools)?;
        let crate_dir = generate::generate(&tools, name)?;

        let snippet = fs::read_to_string(crate_dir.join("justfile.snippet"))?;
        fs::write(
            root.join("justfile"),
            format!("set shell := [\"bash\", \"-eu\", \"-o\", \"pipefail\", \"-c\"]\n\n{snippet}"),
        )?;

        Ok(Self {
            dir,
            name: name.to_string(),
        })
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    /// Simulates the documented "replace the noop bodies" step: rewires the `up` stub to launch
    /// the host's `app` crate.
    ///
    /// # Errors
    ///
    /// Returns an error when the template's stub marker drifted (update [`UP_STUB_MARKER`] and
    /// the template README together).
    pub fn wire_up_to_app(&self) -> Result<()> {
        let main_rs = self
            .dir
            .path()
            .join("tools")
            .join(&self.name)
            .join("src/main.rs");
        let src = fs::read_to_string(&main_rs)?;
        ensure!(
            src.contains(UP_STUB_MARKER),
            "up stub marker not found in {} — template drifted",
            main_rs.display()
        );
        let patched = src.replace(
            UP_STUB_MARKER,
            r#"    proc::run("up", "cargo", &["run", "--quiet", "-p", "app"])?;"#,
        );
        fs::write(&main_rs, patched)?;
        Ok(())
    }
}
