//! Bare-host command sandbox.

use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use tempfile::TempDir;

use crate::run::{self, CommandExecution};

const TOOLS_ALLOWED: &[&str] = &["sh", "mkdir", "chmod", "cat"];

/// An isolated `PATH` and `HOME`.
pub struct Sandbox {
    directory: TempDir,
}

impl Sandbox {
    /// Creates a sandbox.
    ///
    /// # Errors
    ///
    /// Returns an error when setup fails or an allowed tool is missing.
    pub fn new() -> Result<Self> {
        let sandbox = Self {
            directory: tempfile::tempdir()?,
        };
        fs::create_dir_all(sandbox.binary_directory())?;
        fs::create_dir_all(sandbox.home_directory())?;
        let path = std::env::var("PATH").unwrap_or_default();
        for tool in TOOLS_ALLOWED {
            let executable = find_on_path(&path, tool)
                .with_context(|| format!("`{tool}` not found on PATH — the sandbox needs it"))?;
            symlink(executable, sandbox.binary_directory().join(tool))?;
        }
        Ok(sandbox)
    }

    #[must_use]
    pub fn binary_directory(&self) -> PathBuf {
        self.directory.path().join("bin")
    }

    #[must_use]
    pub fn home_directory(&self) -> PathBuf {
        self.directory.path().join("home")
    }

    /// Writes an executable command stub.
    ///
    /// # Errors
    ///
    /// Returns an error when the stub cannot be written.
    pub fn write_stub(&self, name: &str, body: &str) -> Result<()> {
        let path = self.binary_directory().join(name);
        fs::write(&path, body)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        Ok(())
    }

    /// Runs a script inside the sandbox.
    ///
    /// # Errors
    ///
    /// Returns an error when a path is not UTF-8 or the command cannot start.
    pub fn run_script(
        &self,
        script: &Path,
        environment_extra: &[(&str, &str)],
    ) -> Result<CommandExecution> {
        let binary_directory = self.binary_directory();
        let home_directory = self.home_directory();
        let binary_directory = binary_directory
            .to_str()
            .context("non-UTF-8 sandbox binary path")?;
        let home_directory = home_directory
            .to_str()
            .context("non-UTF-8 sandbox home path")?;
        let script = script.to_str().context("non-UTF-8 script path")?;
        let mut environment = vec![("PATH", binary_directory), ("HOME", home_directory)];
        environment.extend_from_slice(environment_extra);
        run::run_in(self.directory.path(), "/bin/sh", &[script], &environment)
    }
}

fn find_on_path(path: &str, tool: &str) -> Option<PathBuf> {
    path_candidates(path, tool).find(|candidate| is_executable(candidate))
}

fn path_candidates<'a>(path: &'a str, tool: &'a str) -> impl Iterator<Item = PathBuf> + 'a {
    path.split(':')
        .filter(|directory| !directory.is_empty())
        .map(move |directory| Path::new(directory).join(tool))
}

fn is_executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_candidates_preserve_order_and_skip_blanks() {
        assert_eq!(
            path_candidates("/first::/second", "tool").collect::<Vec<_>>(),
            [PathBuf::from("/first/tool"), PathBuf::from("/second/tool")]
        );
    }
}
