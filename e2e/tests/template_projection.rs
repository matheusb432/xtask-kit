#![cfg(test)]

//! Canonical template projection.

use std::{collections::BTreeSet, fs, path::Path};

use anyhow::Result;

const PROFILE_PATH: &str = "src/project.rs";
const PROJECT_NAME_CANONICAL: &str = "xtask";
const PROJECT_NAME_TEMPLATE: &str = "{{project-name}}";

fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("e2e crate sits under the repository root")
}

fn projection_paths(root: &Path) -> Result<BTreeSet<String>> {
    let mut paths = BTreeSet::new();
    for directory in ["src", "tests"] {
        for entry in walkdir::WalkDir::new(root.join(directory)) {
            let entry = entry?;
            if entry.file_type().is_file() {
                let relative = entry.path().strip_prefix(root)?;
                let relative = relative.to_string_lossy();
                if relative != PROFILE_PATH {
                    paths.insert(relative.into_owned());
                }
            }
        }
    }
    paths.insert("bootstrap.sh".to_string());
    Ok(paths)
}

#[test]
fn template_matches_the_canonical_xtask() -> Result<()> {
    let repository = repository_root();
    let canonical = repository.join("xtask");
    let template = repository.join("template");
    let paths = projection_paths(&canonical)?;

    assert_eq!(
        fs::read_to_string(canonical.join("Cargo.toml"))?,
        fs::read_to_string(template.join("Cargo.toml"))?
            .replace(PROJECT_NAME_TEMPLATE, PROJECT_NAME_CANONICAL)
    );
    assert_eq!(paths, projection_paths(&template)?);
    for relative in paths {
        assert_eq!(
            fs::read_to_string(canonical.join(&relative))?,
            fs::read_to_string(template.join(&relative))?,
            "{relative}"
        );
    }
    Ok(())
}
