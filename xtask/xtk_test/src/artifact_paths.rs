use std::{
    env,
    ffi::{OsStr, OsString},
    path::{Component, Path, PathBuf},
};

use crate::{Error, Run};

pub(super) struct ArtifactPaths {
    runner: PathBuf,
    artifacts: PathBuf,
    evidence: Option<PathBuf>,
}

impl ArtifactPaths {
    pub(super) fn from_run(run: &Run) -> Result<Self, Error> {
        let runner_path = env::current_dir().map_err(|error| Error::io("read", ".", error))?;

        Ok(Self {
            artifacts: resolve_path(&runner_path, &run.artifacts_path),
            evidence: run
                .evidences_output_path
                .as_deref()
                .map(|path| resolve_path(&runner_path, path)),
            runner: runner_path,
        })
    }

    pub(super) fn logs_path(&self) -> PathBuf {
        self.artifacts.join("logs/tests")
    }

    pub(super) fn evidence_path(&self) -> Option<&Path> {
        self.evidence.as_deref()
    }

    pub(super) fn report_log_path(&self, log_path: &Path) -> Result<String, Error> {
        relative_display_path(&self.runner, log_path)
    }
}

pub(super) fn relative_display_path(runner_path: &Path, path: &Path) -> Result<String, Error> {
    let path = lexical_relative_path(runner_path, path).ok_or_else(|| {
        Error::runner("artifact paths must share the runner path root for JSON reporting")
    })?;

    Ok(display_path(&path))
}

fn resolve_path(runner_path: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        runner_path.join(path)
    }
}

fn lexical_relative_path(runner_path: &Path, path: &Path) -> Option<PathBuf> {
    let runner = normalize_path(runner_path);
    let path = normalize_path(path);
    if runner.prefix != path.prefix || runner.has_root != path.has_root {
        return None;
    }

    let common = runner
        .components
        .iter()
        .zip(&path.components)
        .take_while(|(runner, path)| runner == path)
        .count();
    let mut relative = PathBuf::new();
    for _ in common..runner.components.len() {
        relative.push("..");
    }
    for component in &path.components[common..] {
        relative.push(component);
    }
    if relative.as_os_str().is_empty() {
        relative.push(".");
    }

    Some(relative)
}

fn normalize_path(path: &Path) -> NormalizedPath {
    let mut normalized = NormalizedPath {
        prefix: None,
        has_root: false,
        components: Vec::new(),
    };

    for component in path.components() {
        match component {
            Component::Prefix(prefix) => {
                normalized.prefix = Some(prefix.as_os_str().to_os_string());
            }
            Component::RootDir => normalized.has_root = true,
            Component::CurDir => {}
            Component::ParentDir => {
                if normalized
                    .components
                    .last()
                    .is_some_and(|component| component != OsStr::new(".."))
                {
                    normalized.components.pop();
                } else if !normalized.has_root {
                    normalized.components.push(OsString::from(".."));
                }
            }
            Component::Normal(component) => normalized.components.push(component.to_os_string()),
        }
    }

    normalized
}

fn display_path(path: &Path) -> String {
    let mut display = String::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => display.push_str(&prefix.as_os_str().to_string_lossy()),
            Component::RootDir => {
                if !display.ends_with('/') {
                    display.push('/');
                }
            }
            Component::CurDir => push_component(&mut display, "."),
            Component::ParentDir => push_component(&mut display, ".."),
            Component::Normal(component) => {
                push_component(&mut display, &component.to_string_lossy());
            }
        }
    }

    if display.is_empty() {
        ".".to_string()
    } else {
        display
    }
}

fn push_component(display: &mut String, component: &str) {
    if !display.is_empty() && !display.ends_with('/') {
        display.push('/');
    }
    display.push_str(component);
}

struct NormalizedPath {
    prefix: Option<OsString>,
    has_root: bool,
    components: Vec<OsString>,
}

#[cfg(test)]
mod tests {
    use std::{env, path::PathBuf};

    use super::relative_display_path;

    #[test]
    fn displays_artifact_paths_relative_to_the_runner() {
        let runner_path = env::current_dir().unwrap().join("xtk-test-runner");
        let log_path = runner_path.join(".artifacts/logs/tests/unit.log");

        assert_eq!(
            relative_display_path(&runner_path, &log_path).unwrap(),
            ".artifacts/logs/tests/unit.log"
        );
    }

    #[test]
    fn normalizes_parent_components_before_relativizing() {
        let runner_path = env::current_dir().unwrap().join("xtk-test-runner");
        let log_path = runner_path.join("output/../.artifacts/logs/tests/unit.log");

        assert_eq!(
            relative_display_path(&runner_path, &log_path).unwrap(),
            ".artifacts/logs/tests/unit.log"
        );
    }

    #[cfg(unix)]
    #[test]
    fn preserves_backslashes_inside_unix_path_components() {
        let runner_path = PathBuf::from("/xtk-test-runner");
        let log_path = runner_path.join(".artifacts/logs/tests/unit\\name.log");

        assert_eq!(
            relative_display_path(&runner_path, &log_path).unwrap(),
            ".artifacts/logs/tests/unit\\name.log"
        );
    }
}
