//! Rust source discovery for formatter adapters.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Lists Rust source files under `dir` recursively (sorted); empty when `dir` is absent.
///
/// # Errors
///
/// Returns an error if a directory under `dir` cannot be read.
pub(super) fn rust_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if path.is_dir() {
            out.extend(rust_files(&path)?);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_files_finds_sources_recursively() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("a/b")).unwrap();
        std::fs::write(tmp.path().join("a/x.rs"), "").unwrap();
        std::fs::write(tmp.path().join("a/b/y.rs"), "").unwrap();
        std::fs::write(tmp.path().join("a/notes.md"), "").unwrap();
        let found = rust_files(tmp.path()).unwrap();
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|p| p.extension().unwrap() == "rs"));
        assert!(rust_files(&tmp.path().join("missing")).unwrap().is_empty());
    }
}
