#![cfg(test)]

//! Generated-crate smoke test.

use std::fs;

use anyhow::{Result, ensure};
use xtask_kit_e2e::{host_repo::HostRepo, run};

const MANIFEST_ENTRIES_WORKSPACE: &[&str] = &[
    "edition.workspace = true",
    "rust-version.workspace = true",
    "anyhow = { workspace = true }",
    "assert_cmd = { workspace = true }",
    "clap = { workspace = true }",
    "clap-cargo = { workspace = true }",
    "predicates = { workspace = true }",
    "xtk-test = { git = \"ssh://git@github.com/matheusb432/xtk-test.git\", tag = \"v0.4.1\" }",
    "[lints]\nworkspace = true",
];

#[test]
fn template_expands_clean_and_generated_tests_pass() -> Result<()> {
    let host = HostRepo::scaffold("smoke")?;
    let crate_directory = host.root().join("smoke");

    let manifest = fs::read_to_string(crate_directory.join("Cargo.toml"))?;
    assert!(manifest.contains("name = \"smoke\""), "name not expanded");
    for entry in MANIFEST_ENTRIES_WORKSPACE {
        assert!(manifest.contains(entry), "missing `{entry}`");
    }

    for entry in walkdir::WalkDir::new(&crate_directory) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let content = fs::read_to_string(entry.path())?;
        assert!(
            !content.contains("project-name"),
            "unexpanded Liquid placeholder leaked into {}",
            entry.path().display()
        );
        assert!(
            !content.contains("__crate__"),
            "legacy __crate__ token leaked into {}",
            entry.path().display()
        );
    }

    let snippet = fs::read_to_string(crate_directory.join("justfile.snippet"))?;
    assert!(
        snippet.contains("{{ args }}"),
        "just arg placeholder must survive Liquid expansion"
    );
    assert!(
        !snippet.contains("CARGO_BUILD_BUILD_DIR"),
        "snippet must inherit the machine Cargo cache policy"
    );
    assert!(
        snippet.contains(
            "Set up the repository after Rust is installed. Without Cargo, run `sh smoke/bootstrap.sh`."
        ),
        "snippet must document the optional installer"
    );
    assert!(
        snippet
            .contains("bootstrap *args:\n    cargo run --quiet -p smoke -- bootstrap {{ args }}"),
        "bootstrap recipe must invoke the Rust verb directly"
    );
    assert!(
        !snippet.contains("doctor"),
        "doctor recipe leaked into the snippet"
    );
    assert!(
        !crate_directory.join("doctor.toml").exists(),
        "doctor.toml leaked"
    );
    assert!(
        !crate_directory.join("cargo-generate.toml").exists(),
        "cargo-generate.toml leaked"
    );

    run::run_in(
        host.root(),
        "cargo",
        &["test", "--quiet", "-p", "smoke"],
        &[],
    )?
    .expect_success()?;
    Ok(())
}

#[test]
fn generated_host_ignores_test_artifacts() -> Result<()> {
    let host = HostRepo::scaffold("ignore")?;
    let artifact = host.root().join(".artifacts/e2e/report.json");
    fs::create_dir_all(artifact.parent().expect("artifact has a parent"))?;
    fs::write(&artifact, "{}")?;

    run::run_in(host.root(), "git", &["init", "--quiet"], &[])?.expect_success()?;
    let ignored = run::run_in(
        host.root(),
        "git",
        &[
            "check-ignore",
            "--quiet",
            "--",
            ".artifacts/e2e/report.json",
        ],
        &[],
    )?;
    ensure!(
        ignored.succeeded,
        "generated host does not ignore test artifacts:\n{}",
        ignored.stderr
    );
    Ok(())
}
