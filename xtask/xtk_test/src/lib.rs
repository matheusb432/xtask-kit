mod artifact_paths;
mod capture;
mod definition;
mod engine;
mod error;
mod manifest;
mod output;
mod progress;
mod render;
mod report;

pub use definition::{Run, Test};
pub use error::Error;

pub mod summary;

/// Names the evidence output environment variable.
pub const TEST_EVIDENCES_OUTPUT_PATH_ENV: &str = "TEST_EVIDENCES_OUTPUT_PATH";

/// Parses captured test output into a summary.
pub type SummaryParser = fn(&str) -> Option<String>;

impl Run {
    /// Executes configured tests and writes a human summary or one JSON report.
    ///
    /// Human mode writes its summary to stdout and progress or failure tails to stderr. JSON mode
    /// writes only the completed report to stdout; evidence output writes the same report file.
    ///
    /// # Errors
    ///
    /// Returns [`Error`] when validation, artifact output, process execution, or a selected test
    /// fails.
    pub fn execute(self) -> Result<(), Error> {
        use std::io::IsTerminal;

        let stdout_terminal = std::io::stdout().is_terminal();
        let stderr_terminal = std::io::stderr().is_terminal();
        let stdout = output::SharedWriter::new(std::io::stdout());
        let stderr = output::SharedWriter::new(std::io::stderr());

        self.execute_with_writers(
            &stdout,
            &stderr,
            stdout_terminal,
            stderr_terminal,
            output::TerminalDimensions::live_stderr(),
        )
    }

    fn execute_with_writers(
        self,
        stdout: &output::SharedWriter,
        stderr: &output::SharedWriter,
        stdout_terminal: bool,
        stderr_terminal: bool,
        stderr_dimensions: output::TerminalDimensions,
    ) -> Result<(), Error> {
        self.validate()?;

        if self.json {
            let started = std::time::Instant::now();
            let completed = engine::execute(&self, None, |_| {})?;
            if completed.status == report::Status::Pass {
                progress::record_success(&self, started.elapsed());
            }
            write_bytes(stdout, &completed.json, "stdout")?;
            flush(stdout, "stdout")?;
            return completed.result();
        }

        let started = std::time::Instant::now();
        let mut progress = progress::RunProgress::start(
            &self,
            stderr.clone(),
            stderr_terminal,
            stderr_dimensions,
        )?;
        let mut progress_error = None;
        let verbose_stderr = self.verbose.then_some(stderr);
        let execution = engine::execute(&self, verbose_stderr, |completed| {
            if progress_error.is_none() {
                progress_error = progress.update(completed).err();
            }
        })?;
        if execution.status == report::Status::Pass {
            progress::record_success(&self, started.elapsed());
        }
        if let Some(error) = progress_error {
            return Err(error);
        }
        let completed = execution;
        progress.finish(completed.status)?;

        write_bytes(
            stdout,
            render::summary_table(&self.scope, &completed.tests, stdout_terminal).as_bytes(),
            "stdout",
        )?;
        write_bytes(
            stdout,
            render::footer(&self.artifacts_path).as_bytes(),
            "stdout",
        )?;
        if !self.verbose {
            write_bytes(
                stderr,
                render::failure_tails(&completed.tests).as_bytes(),
                "stderr",
            )?;
        }
        flush(stdout, "stdout")?;
        flush(stderr, "stderr")?;

        completed.result()
    }
}

fn write_bytes(
    writer: &output::SharedWriter,
    bytes: &[u8],
    output: &'static str,
) -> Result<(), Error> {
    writer
        .write_all(bytes)
        .map_err(|error| Error::io("write", output, error))
}

fn flush(writer: &output::SharedWriter, output: &'static str) -> Result<(), Error> {
    writer
        .flush()
        .map_err(|error| Error::io("flush", output, error))
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        io::{self, Write},
    };

    use tempfile::TempDir;

    use crate::{Run, Test};

    const HELPER_BEHAVIOR_ENV: &str = "XTK_TEST_HELPER_BEHAVIOR";

    #[test]
    fn human_output_has_a_summary_and_footer_without_json_or_protocol() {
        let temp = TempDir::new().unwrap();
        let (result, stdout, stderr) = execute_with_writers(
            Run::new("all", [helper_test("unit", "evidence")]).artifacts_path(temp.path()),
        );

        assert!(result.is_ok());
        assert!(stdout.contains("## All Summary\n"));
        assert!(stdout.contains(&format!("logs {}/logs/tests\n", temp.path().display())));
        assert!(!stdout.starts_with('{'));
        assert!(!stdout.contains("RESULT"));
        assert!(stderr.contains("all 0/1 estimating...\n"));
        assert!(stderr.contains("all 1/1 pass\n"));
        assert!(!stdout.contains('\x1b'));
        assert!(!stderr.contains('\x1b'));
        assert!(temp.path().join("timings/tests/all.txt").is_file());
    }

    #[test]
    fn json_output_is_a_report_without_human_output() {
        let temp = TempDir::new().unwrap();
        let (result, stdout, stderr) = execute_with_writers(
            Run::new("all", [helper_test("unit", "evidence")])
                .json(true)
                .verbose(true)
                .artifacts_path(temp.path()),
        );

        assert!(result.is_ok());
        let report = serde_json::from_str::<serde_json::Value>(&stdout).unwrap();
        assert_eq!(report["scope"], "all");
        assert_eq!(report["status"], "pass");
        assert!(!stdout.contains("## All Summary"));
        assert!(!stdout.contains('\x1b'));
        assert!(stderr.is_empty());
        assert!(temp.path().join("timings/tests/all.txt").is_file());
    }

    #[test]
    fn json_stdout_matches_the_evidence_report() {
        let temp = TempDir::new().unwrap();
        let evidence_path = temp.path().join("evidence");
        let (result, stdout, _) = execute_with_writers(
            Run::new("e2e", [helper_test("e2e", "evidence").accepts_evidences()])
                .json(true)
                .artifacts_path(temp.path().join(".artifacts"))
                .evidences_output_path(Some(evidence_path.clone())),
        );

        assert!(result.is_ok());
        assert_eq!(
            stdout.as_bytes(),
            fs::read(evidence_path.join("report.json")).unwrap()
        );
    }

    #[test]
    fn failed_runs_write_the_report_before_returning_an_error() {
        let temp = TempDir::new().unwrap();
        let (result, stdout, stderr) = execute_with_writers(
            Run::new("all", [helper_test("unit", "failure")]).artifacts_path(temp.path()),
        );

        assert!(result.is_err());
        assert!(stdout.contains("## All Summary\n"));
        assert!(stdout.contains(&format!("logs {}/logs/tests\n", temp.path().display())));
        assert!(stderr.contains("--- unit failed (tail) ---\n"));
        assert!(!temp.path().join("timings/tests/all.txt").exists());
    }

    #[test]
    fn validation_fails_before_creating_artifacts() {
        let temp = TempDir::new().unwrap();
        let artifacts_path = temp.path().join(".artifacts");
        let (result, _, _) =
            execute_with_writers(Run::new("all", []).artifacts_path(&artifacts_path));

        assert!(result.is_err());
        assert!(!artifacts_path.exists());
    }

    #[test]
    fn verbose_process_echo_uses_the_injected_stderr_writer() {
        let temp = TempDir::new().unwrap();
        let (result, stdout, stderr) = execute_with_writers(
            Run::new("all", [helper_test("unit", "evidence")])
                .verbose(true)
                .artifacts_path(temp.path()),
        );

        assert!(result.is_ok());
        assert!(stderr.contains("evidence=absent\n"));
        assert!(!stdout.contains("evidence=absent\n"));
    }

    #[test]
    fn interactive_writer_seam_returns_after_bounded_engine_polls() {
        let temp = TempDir::new().unwrap();
        let started = std::time::Instant::now();
        let (result, _, stderr) = execute_with_writers_with_terminal(
            Run::new(
                "all",
                [helper_test("unit", "sleep").timeout(std::time::Duration::from_millis(10))],
            )
            .artifacts_path(temp.path()),
            false,
            true,
            80,
        );

        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        assert!(result.is_err());
        assert!(stderr.contains("\x1b[31mall 1/1 fail\x1b[0m"));
    }

    #[test]
    fn interactive_writer_error_returns_from_execute() {
        let temp = TempDir::new().unwrap();
        let (stdout, _) = crate::output::shared_buffer();
        let stderr = crate::output::SharedWriter::new(ActiveUpdateFailureWriter);
        let result = Run::new("all", [helper_test("unit", "evidence")])
            .artifacts_path(temp.path())
            .execute_with_writers(
                &stdout,
                &stderr,
                false,
                true,
                crate::output::TerminalDimensions::fixed(80),
            );

        assert!(result.is_err());
    }

    fn execute_with_writers(run: Run) -> (Result<(), crate::Error>, String, String) {
        execute_with_writers_with_terminal(run, false, false, 80)
    }

    fn execute_with_writers_with_terminal(
        run: Run,
        stdout_terminal: bool,
        stderr_terminal: bool,
        stderr_width: u16,
    ) -> (Result<(), crate::Error>, String, String) {
        let (stdout, stdout_bytes) = crate::output::shared_buffer();
        let (stderr, stderr_bytes) = crate::output::shared_buffer();
        let result = run.execute_with_writers(
            &stdout,
            &stderr,
            stdout_terminal,
            stderr_terminal,
            crate::output::TerminalDimensions::fixed(stderr_width),
        );

        (
            result,
            String::from_utf8(crate::output::read_buffer(&stdout_bytes)).unwrap(),
            String::from_utf8(crate::output::read_buffer(&stderr_bytes)).unwrap(),
        )
    }

    fn helper_test(label: &str, behavior: &str) -> Test {
        Test::new(label, env::current_exe().unwrap().into_os_string())
            .args(["--exact", "engine::tests::worker_entrypoint", "--nocapture"])
            .env(HELPER_BEHAVIOR_ENV, behavior)
    }

    struct ActiveUpdateFailureWriter;

    impl Write for ActiveUpdateFailureWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if bytes
                .windows(b"all 1/1 estimating...".len())
                .any(|window| window == b"all 1/1 estimating...")
            {
                Err(io::Error::other("active update write failure"))
            } else {
                Ok(bytes.len())
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}
