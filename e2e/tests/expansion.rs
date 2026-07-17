//! Generated-crate smoke test.

use std::fs;

use anyhow::Result;
use xtask_kit_e2e::{host_repo::HostRepo, run};

const MANIFEST_ENTRIES_WORKSPACE: &[&str] = &[
    "edition.workspace = true",
    "rust-version.workspace = true",
    "anyhow = { workspace = true }",
    "assert_cmd = { workspace = true }",
    "clap = { workspace = true }",
    "clap-cargo = { workspace = true }",
    "predicates = { workspace = true }",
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
        snippet.contains("export CARGO_BUILD_BUILD_DIR := \"target/build\""),
        "snippet must isolate Cargo build artifacts"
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
