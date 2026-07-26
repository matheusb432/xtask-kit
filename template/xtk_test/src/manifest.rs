use std::path::PathBuf;

use crate::error::Error;

pub(super) fn evidences_output_path(manifest: &str) -> Result<PathBuf, Error> {
    let manifest = toml::from_str::<toml::Value>(manifest)
        .map_err(|error| Error::configuration(error.to_string()))?;
    let path = manifest
        .get("package")
        .and_then(toml::Value::as_table)
        .and_then(|package| package.get("metadata"))
        .and_then(toml::Value::as_table)
        .and_then(|metadata| metadata.get("xtk_test"))
        .and_then(toml::Value::as_table)
        .and_then(|xtk_test| xtk_test.get("evidences"))
        .and_then(toml::Value::as_table)
        .and_then(|evidences| evidences.get(crate::TEST_EVIDENCES_OUTPUT_PATH_ENV))
        .and_then(toml::Value::as_str)
        .ok_or_else(|| Error::configuration("missing TEST_EVIDENCES_OUTPUT_PATH"))?;

    Ok(PathBuf::from(path))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const MANIFEST: &str = r#"[package.metadata.xtk_test.evidences]
TEST_EVIDENCES_OUTPUT_PATH = ".artifacts/e2e"
"#;

    #[test]
    fn reads_the_fixed_evidences_output_path() {
        assert_eq!(
            evidences_output_path(MANIFEST).unwrap(),
            PathBuf::from(".artifacts/e2e")
        );
    }

    #[test]
    fn rejects_missing_or_non_string_fixed_evidences_output_paths() {
        for manifest in [
            "",
            "[package.metadata.xtk_test]",
            "[package.metadata.xtk_test.evidences]",
            "[package.metadata.xtk_test.evidences]\nTEST_EVIDENCES_OUTPUT_PATH = 1",
            "[package.metadata.xtk_test.evidences]\nEVIDENCES_OUTPUT_PATH = \".artifacts/e2e\"",
            "[package",
        ] {
            assert!(evidences_output_path(manifest).is_err());
        }
    }
}
