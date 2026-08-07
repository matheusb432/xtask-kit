use std::{
    ffi::OsStr,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, ensure};
use tempfile::TempDir;

const TOOLS_ALLOWED: &[&str] = &["sh", "mkdir", "chmod", "cat"];

pub(super) struct Sandbox {
    directory: TempDir,
}

impl Sandbox {
    pub(super) fn new() -> Result<Self> {
        let sandbox = Self {
            directory: tempfile::tempdir()?,
        };
        fs::create_dir_all(sandbox.binary_directory())?;
        fs::create_dir_all(sandbox.home_directory())?;

        let path = std::env::var_os("PATH").unwrap_or_default();
        for tool in TOOLS_ALLOWED {
            let executable =
                find_on_path(&path, tool).with_context(|| format!("`{tool}` not found on PATH"))?;
            symlink(executable, sandbox.binary_directory().join(tool))?;
        }
        Ok(sandbox)
    }

    fn binary_directory(&self) -> PathBuf {
        self.directory.path().join("bin")
    }

    pub(super) fn home_directory(&self) -> PathBuf {
        self.directory.path().join("home")
    }

    pub(super) fn write_stub(&self, name: &str, body: &str) -> Result<()> {
        let path = self.binary_directory().join(name);
        fs::write(&path, body)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        Ok(())
    }

    pub(super) fn run_script(
        &self,
        script: &Path,
        environment_extra: &[(&str, &OsStr)],
    ) -> Result<()> {
        let mut command = Command::new("/bin/sh");
        command
            .arg(script)
            .current_dir(self.directory.path())
            .env_clear()
            .env("PATH", self.binary_directory())
            .env("HOME", self.home_directory());
        if let Some(profile_path) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile_path);
        }
        for (key, value) in environment_extra {
            command.env(key, value);
        }

        let output = command.output().context("running bootstrap.sh")?;
        ensure!(
            output.status.success(),
            "bootstrap.sh failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(())
    }
}

fn find_on_path(path: &OsStr, tool: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|directory| !directory.as_os_str().is_empty())
        .map(|directory| directory.join(tool))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}
