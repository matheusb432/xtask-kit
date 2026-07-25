use std::{collections::BTreeSet, ffi::OsString, path::PathBuf, time::Duration};

use crate::{SummaryParser, error::Error, manifest};

/// Defines a test command.
pub struct Test {
    pub(super) label: String,
    pub(super) program: OsString,
    pub(super) arguments: Vec<OsString>,
    pub(super) arguments_verbose: Vec<OsString>,
    pub(super) current_dir: Option<PathBuf>,
    pub(super) environment: Vec<(OsString, OsString)>,
    pub(super) summary_parser: Option<SummaryParser>,
    pub(super) accepts_evidences: bool,
    pub(super) timeout: Duration,
}

impl Test {
    /// Creates a test definition.
    #[must_use]
    pub fn new(label: impl Into<String>, program: impl Into<OsString>) -> Self {
        #[expect(
            clippy::duration_suboptimal_units,
            reason = "Keeps the public default explicit."
        )]
        let timeout = Duration::from_secs(30 * 60);

        Self {
            label: label.into(),
            program: program.into(),
            arguments: Vec::new(),
            arguments_verbose: Vec::new(),
            current_dir: None,
            environment: Vec::new(),
            summary_parser: None,
            accepts_evidences: false,
            timeout,
        }
    }

    /// Appends an argument.
    #[must_use]
    pub fn arg(mut self, argument: impl Into<OsString>) -> Self {
        self.arguments.push(argument.into());
        self
    }

    /// Appends arguments.
    #[must_use]
    pub fn args(mut self, arguments: impl IntoIterator<Item = impl Into<OsString>>) -> Self {
        self.arguments.extend(arguments.into_iter().map(Into::into));
        self
    }

    /// Appends arguments for verbose runs.
    #[must_use]
    pub fn verbose_arguments(
        mut self,
        arguments: impl IntoIterator<Item = impl Into<OsString>>,
    ) -> Self {
        self.arguments_verbose
            .extend(arguments.into_iter().map(Into::into));
        self
    }

    /// Sets the test working directory.
    #[must_use]
    pub fn current_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.current_dir = Some(path.into());
        self
    }

    /// Appends a process environment value.
    #[must_use]
    pub fn env(mut self, name: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.environment.push((name.into(), value.into()));
        self
    }

    /// Sets the captured-output parser.
    #[must_use]
    pub fn summary_parser(mut self, parser: SummaryParser) -> Self {
        self.summary_parser = Some(parser);
        self
    }

    /// Marks the test as accepting evidences.
    #[must_use]
    pub fn accepts_evidences(mut self) -> Self {
        self.accepts_evidences = true;
        self
    }

    /// Sets the process timeout.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

/// Groups test definitions for one run.
pub struct Run {
    pub(super) scope: String,
    pub(super) tests: Vec<Test>,
    pub(super) verbose: bool,
    pub(super) json: bool,
    pub(super) artifacts_path: PathBuf,
    pub(super) evidences_output_path: Option<PathBuf>,
}

impl Run {
    /// Creates a test run.
    #[must_use]
    pub fn new(scope: impl Into<String>, tests: impl IntoIterator<Item = Test>) -> Self {
        Self {
            scope: scope.into(),
            tests: tests.into_iter().collect(),
            verbose: false,
            json: false,
            artifacts_path: PathBuf::from(".artifacts"),
            evidences_output_path: None,
        }
    }

    /// Sets verbose mode.
    #[must_use]
    pub fn verbose(mut self, verbose: bool) -> Self {
        self.verbose = verbose;
        self
    }

    /// Sets JSON mode.
    #[must_use]
    pub fn json(mut self, json: bool) -> Self {
        self.json = json;
        self
    }

    /// Sets the artifact root.
    #[must_use]
    pub fn artifacts_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.artifacts_path = path.into();
        self
    }

    /// Sets the evidence output path.
    #[must_use]
    pub fn evidences_output_path(mut self, path: Option<PathBuf>) -> Self {
        self.evidences_output_path = path;
        self
    }

    /// Loads the fixed evidence output path when enabled.
    pub fn evidences_from_cargo_manifest(
        mut self,
        enabled: bool,
        manifest: &str,
    ) -> Result<Self, Error> {
        if !enabled {
            self.evidences_output_path = None;
            return Ok(self);
        }

        self.evidences_output_path = Some(manifest::evidences_output_path(manifest)?);
        self.validate()?;
        Ok(self)
    }

    pub(super) fn validate(&self) -> Result<(), Error> {
        validate_tests(&self.tests)?;
        if self.evidences_output_path.is_some()
            && !self.tests.iter().any(|test| test.accepts_evidences)
        {
            return Err(Error::configuration(
                "evidence output requires an evidence-accepting test",
            ));
        }
        Ok(())
    }
}

fn validate_tests(tests: &[Test]) -> Result<(), Error> {
    if tests.is_empty() {
        return Err(Error::configuration("test runs require at least one test"));
    }

    let mut labels = BTreeSet::new();
    for test in tests {
        if !valid_label(&test.label) {
            return Err(Error::configuration("test labels must be path safe"));
        }
        if !labels.insert(test.label.to_ascii_lowercase()) {
            return Err(Error::configuration("test labels must be unique"));
        }
    }
    Ok(())
}

fn valid_label(label: &str) -> bool {
    !label.is_empty()
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        && !windows_device_label(label)
}

fn windows_device_label(label: &str) -> bool {
    matches!(
        label.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::Duration};

    use super::*;

    #[test]
    fn validates_unique_path_safe_labels() {
        let tests = [Test::new("unit", "cargo"), Test::new("e2e", "cargo")];

        assert!(validate_tests(&tests).is_ok());
    }

    #[test]
    fn rejects_empty_invalid_and_duplicate_labels() {
        assert!(validate_tests(&[Test::new("", "cargo")]).is_err());
        assert!(validate_tests(&[Test::new("unit/test", "cargo")]).is_err());
        assert!(
            validate_tests(&[Test::new("unit", "cargo"), Test::new("unit", "cargo"),]).is_err()
        );
    }

    #[test]
    fn rejects_ascii_case_insensitive_duplicate_labels() {
        assert!(validate_tests(&[Test::new("unit", "cargo"), Test::new("UNIT", "cargo")]).is_err());
    }

    #[test]
    fn rejects_windows_device_labels() {
        for label in ["CON", "prn", "AUX", "nul", "COM1", "com9", "LPT1", "lpt9"] {
            assert!(validate_tests(&[Test::new(label, "cargo")]).is_err());
        }
        assert!(validate_tests(&[Test::new("COM0", "cargo")]).is_ok());
        assert!(validate_tests(&[Test::new("LPT10", "cargo")]).is_ok());
    }

    #[test]
    fn defaults_to_a_thirty_minute_timeout() {
        assert_eq!(Test::new("unit", "cargo").timeout, Duration::from_mins(30));
    }

    #[test]
    fn disabling_evidences_skips_manifest_parsing_and_clears_the_path() {
        let run = Run::new("e2e", [Test::new("e2e", "cargo").accepts_evidences()])
            .evidences_output_path(Some(PathBuf::from(".artifacts/e2e")))
            .evidences_from_cargo_manifest(false, "[package")
            .unwrap();

        assert_eq!(run.evidences_output_path, None);
    }

    #[test]
    fn enabled_evidences_require_an_accepting_test() {
        let result = Run::new("e2e", [Test::new("e2e", "cargo")])
            .evidences_from_cargo_manifest(
                true,
                "[package.metadata.xtk_test.evidences]\nTEST_EVIDENCES_OUTPUT_PATH = \".artifacts/e2e\"",
            );

        assert!(result.is_err());
    }
}
