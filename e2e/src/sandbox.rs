//! A PATH-allowlist sandbox simulating a bare box: children see only an allowlisted bin dir
//! (symlinked real tools + test-authored stubs) and a scratch HOME. `cargo` is deliberately
//! absent unless a test stubs it — that absence is the "new box".

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use tempfile::TempDir;

use crate::run::{self, Exec};

/// Real tools every sandboxed script may rely on (`sh` for pipes, coreutils for the fake
/// installer). Symlinked from the test process's PATH at construction.
const ALLOWLIST: &[&str] = &["sh", "mkdir", "chmod", "cat"];

pub struct Sandbox {
    dir: TempDir,
}

impl Sandbox {
    /// Creates the sandbox bin + home dirs and links the allowlisted real tools.
    ///
    /// # Errors
    ///
    /// Returns an error when an allowlisted tool is missing from the test process's PATH.
    pub fn new() -> Result<Self> {
        let sandbox = Self {
            dir: tempfile::tempdir()?,
        };
        fs::create_dir_all(sandbox.bin())?;
        fs::create_dir_all(sandbox.home())?;
        let path = std::env::var("PATH").unwrap_or_default();
        for tool in ALLOWLIST {
            let real = find_on_path(&path, tool)
                .with_context(|| format!("`{tool}` not found on PATH — the sandbox needs it"))?;
            symlink(real, sandbox.bin().join(tool))?;
        }
        Ok(sandbox)
    }

    #[must_use]
    pub fn bin(&self) -> PathBuf {
        self.dir.path().join("bin")
    }

    #[must_use]
    pub fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    /// Writes an executable stub named `name` into the sandbox bin.
    ///
    /// # Errors
    ///
    /// Returns an error when the stub cannot be written or made executable.
    pub fn write_stub(&self, name: &str, body: &str) -> Result<()> {
        let path = self.bin().join(name);
        fs::write(&path, body)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        Ok(())
    }

    /// Runs `/bin/sh <script>` with PATH = the sandbox bin only, HOME = the sandbox home, plus
    /// `envs`. A non-zero exit is data for the caller's assertion.
    ///
    /// # Errors
    ///
    /// Returns an error when the child cannot be spawned or a path is not UTF-8.
    pub fn run_script(&self, script: &Path, envs: &[(&str, &str)]) -> Result<Exec> {
        let bin = self.bin();
        let home = self.home();
        let bin = bin.to_str().context("non-UTF-8 sandbox bin path")?;
        let home = home.to_str().context("non-UTF-8 sandbox home path")?;
        let script = script.to_str().context("non-UTF-8 script path")?;
        let mut env_pairs = vec![("PATH", bin), ("HOME", home)];
        env_pairs.extend_from_slice(envs);
        run::run_in(self.dir.path(), "/bin/sh", &[script], &env_pairs)
    }
}

/// Finds `tool` as an executable file in a `:`-separated PATH string.
#[must_use]
pub fn find_on_path(path: &str, tool: &str) -> Option<PathBuf> {
    path.split(':')
        .filter(|dir| !dir.is_empty())
        .map(|dir| Path::new(dir).join(tool))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    path.metadata()
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_on_path_walks_entries_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let hit = dir.path().join("tool");
        fs::write(&hit, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&hit, fs::Permissions::from_mode(0o755)).unwrap();

        let empty = tempfile::tempdir().unwrap();
        let path = format!("{}:{}", empty.path().display(), dir.path().display());
        assert_eq!(find_on_path(&path, "tool"), Some(hit));
        assert_eq!(find_on_path(&path, "absent"), None);
    }

    #[test]
    fn find_on_path_skips_non_executables() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("tool");
        fs::write(&plain, "data").unwrap();
        fs::set_permissions(&plain, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(
            find_on_path(&dir.path().display().to_string(), "tool"),
            None
        );
    }

    #[test]
    fn sandbox_children_see_only_the_allowlist() {
        let sandbox = Sandbox::new().unwrap();
        let probe = sandbox.dir.path().join("probe.sh");
        fs::write(&probe, "command -v cargo && exit 1\nexit 0\n").unwrap();
        let out = sandbox.run_script(&probe, &[]).unwrap();
        assert!(out.success, "cargo must be invisible inside the sandbox");
    }
}
