use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, ensure};
use tempfile::TempDir;

const GENERATED_PACKAGE: &str = "generated-xtask";
const WORKSPACE_POLICY_HEADER: &str = "[workspace.package]";

#[test]
fn generated_xtask_formats_and_runs_focused_tests() -> Result<()> {
    let repository = repository_root()?;
    let host = TempDir::new()?;
    fs::write(
        host.path().join("Cargo.toml"),
        host_manifest(include_str!("../../Cargo.toml"))?,
    )?;

    run(
        Command::new("cargo")
            .current_dir(host.path())
            .env("CARGO_NET_OFFLINE", "true")
            .args(["generate", "--path"])
            .arg(repository.join("template"))
            .args([
                "--name",
                GENERATED_PACKAGE,
                "--destination",
                host.path().to_str().context("non-UTF-8 host path")?,
                "--vcs",
                "none",
            ]),
        "generate xtask",
    )?;

    let generated = host.path().join(GENERATED_PACKAGE);
    let snippet = fs::read_to_string(generated.join("justfile.snippet"))?;
    fs::write(
        host.path().join("justfile"),
        format!("set shell := [\"bash\", \"-eu\", \"-o\", \"pipefail\", \"-c\"]\n\n{snippet}"),
    )?;

    run(
        Command::new("just")
            .current_dir(host.path())
            .env("CARGO_NET_OFFLINE", "true")
            .arg("fmt-check"),
        "check generated formatting",
    )?;
    run(
        Command::new("just")
            .current_dir(host.path())
            .env("CARGO_NET_OFFLINE", "true")
            .args(["test", "--", "-p", GENERATED_PACKAGE]),
        "run generated tests",
    )
}

fn repository_root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .context("xtask manifest has no parent")
}

fn host_manifest(root_manifest: &str) -> Result<String> {
    let policy_offset = root_manifest
        .find(WORKSPACE_POLICY_HEADER)
        .context("root manifest has no workspace package policy")?;
    Ok(format!(
        "[workspace]\nresolver = \"3\"\nmembers = [\"{GENERATED_PACKAGE}\"]\n\n{}",
        &root_manifest[policy_offset..]
    ))
}

fn run(command: &mut Command, label: &str) -> Result<()> {
    let output = command
        .output()
        .with_context(|| format!("spawning {label}"))?;
    ensure!(
        output.status.success(),
        "{label} failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}
