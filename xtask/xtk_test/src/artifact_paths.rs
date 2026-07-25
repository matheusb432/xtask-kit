use std::{
    env,
    path::{Component, Path, PathBuf},
};

use crate::{Error, Run};

pub(super) struct ArtifactPaths {
    artifacts: PathBuf,
    configured_artifacts: PathBuf,
    evidence: Option<PathBuf>,
}

impl ArtifactPaths {
    pub(super) fn from_run(run: &Run) -> Result<Self, Error> {
        let runner_path = env::current_dir().map_err(|error| Error::io("read", ".", error))?;

        Ok(Self {
            artifacts: resolve_path(&runner_path, &run.artifacts_path),
            configured_artifacts: run.artifacts_path.clone(),
            evidence: run
                .evidences_output_path
                .as_deref()
                .map(|path| resolve_path(&runner_path, path)),
        })
    }

    pub(super) fn logs_path(&self) -> PathBuf {
        self.artifacts.join("logs/tests")
    }

    pub(super) fn evidence_path(&self) -> Option<&Path> {
        self.evidence.as_deref()
    }

    pub(super) fn report_log_path(&self, log_path: &Path) -> Result<String, Error> {
        let log_name = log_path
            .file_name()
            .ok_or_else(|| Error::runner("test log path has no file name"))?;
        let configured_log_path = self.configured_artifacts.join("logs/tests").join(log_name);

        Ok(display_path(&configured_log_path))
    }
}

fn resolve_path(runner_path: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        runner_path.join(path)
    }
}

fn display_path(path: &Path) -> String {
    let mut display = String::new();
    let mut separator_needed = false;
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => {
                display.push_str(&prefix.as_os_str().to_string_lossy());
                separator_needed = false;
            }
            Component::RootDir => {
                if !display.ends_with('/') {
                    display.push('/');
                }
                separator_needed = false;
            }
            Component::CurDir => push_component(&mut display, &mut separator_needed, "."),
            Component::ParentDir => push_component(&mut display, &mut separator_needed, ".."),
            Component::Normal(component) => {
                push_component(
                    &mut display,
                    &mut separator_needed,
                    &component.to_string_lossy(),
                );
            }
        }
    }

    if display.is_empty() {
        ".".to_string()
    } else {
        display
    }
}

fn push_component(display: &mut String, separator_needed: &mut bool, component: &str) {
    if *separator_needed && !display.ends_with('/') {
        display.push('/');
    }
    display.push_str(component);
    *separator_needed = true;
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::ArtifactPaths;
    use crate::{Run, Test};

    #[test]
    fn report_path_preserves_relative_artifact_root_spelling() {
        let configured_root = PathBuf::from("symlink/../.artifacts");
        let run = Run::new("all", [Test::new("unit", "cargo")]).artifacts_path(&configured_root);
        let paths = ArtifactPaths::from_run(&run).unwrap();

        assert_eq!(
            paths
                .report_log_path(&paths.logs_path().join("unit.log"))
                .unwrap(),
            "symlink/../.artifacts/logs/tests/unit.log"
        );
    }

    #[test]
    fn report_path_keeps_absolute_artifact_roots_absolute() {
        #[cfg(windows)]
        let configured_root = PathBuf::from(r"Z:\xtk-artifacts");
        #[cfg(not(windows))]
        let configured_root = PathBuf::from("/xtk-artifacts");
        let run = Run::new("all", [Test::new("unit", "cargo")]).artifacts_path(&configured_root);
        let paths = ArtifactPaths::from_run(&run).unwrap();

        #[cfg(windows)]
        let expected = "Z:/xtk-artifacts/logs/tests/unit.log";
        #[cfg(not(windows))]
        let expected = "/xtk-artifacts/logs/tests/unit.log";
        assert_eq!(
            paths
                .report_log_path(&paths.logs_path().join("unit.log"))
                .unwrap(),
            expected
        );
    }

    #[cfg(unix)]
    #[test]
    fn report_path_preserves_backslashes_inside_unix_components() {
        let configured_root = PathBuf::from(".artifacts\\name");
        let run = Run::new("all", [Test::new("unit", "cargo")]).artifacts_path(&configured_root);
        let paths = ArtifactPaths::from_run(&run).unwrap();

        assert_eq!(
            paths
                .report_log_path(&paths.logs_path().join("unit.log"))
                .unwrap(),
            ".artifacts\\name/logs/tests/unit.log"
        );
    }
}
