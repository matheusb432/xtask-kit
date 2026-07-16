//! Expansion smoke: the template generates cleanly (no leaked placeholders or template-repo
//! files) and the generated crate's own test suite passes. Port of the former bash `just test`.

use std::fs;

use anyhow::Result;
use xtask_kit_e2e::{generate, run};

#[test]
fn template_expands_clean_and_generated_tests_pass() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let crate_dir = generate::generate(tmp.path(), "smoke")?;

    let manifest = fs::read_to_string(crate_dir.join("Cargo.toml"))?;
    assert!(
        manifest.contains(r#"name = "smoke""#),
        "crate name not substituted"
    );

    for entry in walkdir::WalkDir::new(&crate_dir) {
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
        // Scrub guard: the shipped template must stay free of upstream/private markers so the
        // public generator never emits them (enforce-don't-exhort — keeps template/ clean forever).
        for marker in ["shared tooling", "ADR-", "doctor"] {
            assert!(
                !content.contains(marker),
                "scrub marker `{marker}` leaked into {}",
                entry.path().display()
            );
        }
    }

    let snippet = fs::read_to_string(crate_dir.join("justfile.snippet"))?;
    assert!(
        snippet.contains("{{ args }}"),
        "just arg placeholder must survive Liquid expansion"
    );
    assert!(
        snippet.contains("Run `sh smoke/bootstrap.sh` manually if Cargo is missing."),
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
        !crate_dir.join("doctor.toml").exists(),
        "doctor.toml leaked"
    );
    assert!(
        !crate_dir.join("cargo-generate.toml").exists(),
        "cargo-generate.toml leaked"
    );

    run::run_in(&crate_dir, "cargo", &["test", "--quiet"], &[])?.expect_success()?;
    Ok(())
}
