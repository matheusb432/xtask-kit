use std::{
    collections::VecDeque,
    fmt::Write as FmtWrite,
    fs::File,
    io::{self, Write},
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use command_group::CommandGroup;

use crate::{
    Run, TEST_EVIDENCES_OUTPUT_PATH_ENV, Test,
    output::SharedWriter,
    report::{CompletedTest, Status},
};

mod lifecycle;
mod spool;

use lifecycle::{WaitResult, wait_for_lifecycle};
use spool::OutputSpools;

const CAPTURE_BYTES_MAX: usize = 1024 * 1024;

pub(super) fn capture(
    run: &Run,
    test: &Test,
    evidence_path: Option<&Path>,
    log_file: File,
    log_path: PathBuf,
    verbose_stderr: Option<SharedWriter>,
) -> CompletedTest {
    let started = std::time::Instant::now();
    let mut sink = CaptureSink::new(log_file, verbose_stderr);
    let mut spools = match OutputSpools::new(&log_path) {
        Ok(spools) => spools,
        Err(error) => {
            let reason = format!("failed to create test output spools: {error}");
            return failed_test(test, log_path, started, &mut sink, &reason);
        }
    };
    let output = match spools.child_stdio() {
        Ok(output) => output,
        Err(error) => {
            let mut reason = format!("failed to open test output spools: {error}");
            if let Err(error) = spools.remove() {
                let _ = write!(reason, "; {error}");
            }
            return failed_test(test, log_path, started, &mut sink, &reason);
        }
    };

    let mut command = command(run, test, evidence_path, output);
    let mut child = match command.group_spawn() {
        Ok(child) => child,
        Err(error) => {
            let mut reason = format!("failed to spawn test process: {error}");
            if let Err(error) = spools.remove() {
                let _ = write!(reason, "; {error}");
            }
            return failed_test(test, log_path, started, &mut sink, &reason);
        }
    };

    let wait_result = wait_for_lifecycle(&mut child, &mut spools, &mut sink, test.timeout);
    let spool_removal = spools.remove();

    let mut status = Status::Pass;
    match wait_result {
        WaitResult::Exited(exit_status) if exit_status.success() => {}
        WaitResult::Exited(exit_status) => {
            status = Status::Fail;
            record_failure(
                &mut sink,
                &format!("test process exited unsuccessfully: {exit_status}"),
            );
        }
        WaitResult::TimedOut => {
            status = Status::Fail;
            record_failure(&mut sink, "test process timed out");
        }
        WaitResult::Failed(reason) => {
            status = Status::Fail;
            record_failure(&mut sink, &reason);
        }
    }
    if let Err(error) = spool_removal {
        status = Status::Fail;
        record_failure(&mut sink, &error);
    }

    let mut captured_output = match captured_output(&mut sink) {
        Ok(output) => output,
        Err(reason) => {
            status = Status::Fail;
            record_failure(&mut sink, &reason);
            captured_output_lossy(&mut sink)
        }
    };

    let summary = match test.summary_parser {
        Some(parser) => {
            if let Ok(summary) = panic::catch_unwind(AssertUnwindSafe(|| parser(&captured_output)))
            {
                summary
            } else {
                status = Status::Fail;
                record_failure(&mut sink, "test summary parser panicked");
                captured_output = captured_output_lossy(&mut sink);
                None
            }
        }
        None => None,
    };

    CompletedTest {
        label: test.label.clone(),
        status,
        summary,
        elapsed: started.elapsed(),
        log_path,
        captured_output,
    }
}

fn command(
    run: &Run,
    test: &Test,
    evidence_path: Option<&Path>,
    (stdout, stderr): (Stdio, Stdio),
) -> Command {
    let mut command = Command::new(&test.program);
    command.args(&test.arguments);
    if run.verbose {
        command.args(&test.arguments_verbose);
    }
    if let Some(current_dir) = &test.current_dir {
        command.current_dir(current_dir);
    }

    command.env_remove(TEST_EVIDENCES_OUTPUT_PATH_ENV);
    for (name, value) in &test.environment {
        command.env(name, value);
    }
    command.env_remove(TEST_EVIDENCES_OUTPUT_PATH_ENV);
    if test.accepts_evidences
        && let Some(evidence_path) = evidence_path
    {
        command.env(TEST_EVIDENCES_OUTPUT_PATH_ENV, evidence_path);
    }

    command.stdin(Stdio::null()).stdout(stdout).stderr(stderr);
    command
}

fn failed_test(
    test: &Test,
    log_path: PathBuf,
    started: std::time::Instant,
    sink: &mut CaptureSink,
    reason: &str,
) -> CompletedTest {
    record_failure(sink, reason);
    let captured_output = match captured_output(sink) {
        Ok(output) => output,
        Err(_) => captured_output_lossy(sink),
    };

    CompletedTest {
        label: test.label.clone(),
        status: Status::Fail,
        summary: None,
        elapsed: started.elapsed(),
        log_path,
        captured_output,
    }
}

fn record_failure(sink: &mut CaptureSink, reason: &str) {
    let _ = sink.append_reason(reason);
}

fn captured_output(sink: &mut CaptureSink) -> Result<String, String> {
    sink.flush()
        .map_err(|error| format!("failed to flush test log: {error}"))?;
    Ok(sink.output_lossy())
}

fn captured_output_lossy(sink: &mut CaptureSink) -> String {
    sink.output_lossy()
}

struct CaptureSink {
    log_file: File,
    output: VecDeque<u8>,
    verbose_stderr: Option<SharedWriter>,
}

impl CaptureSink {
    fn new(log_file: File, verbose_stderr: Option<SharedWriter>) -> Self {
        Self {
            log_file,
            output: VecDeque::with_capacity(CAPTURE_BYTES_MAX),
            verbose_stderr,
        }
    }

    fn write_chunk(&mut self, chunk: &[u8]) -> io::Result<()> {
        self.log_file.write_all(chunk)?;
        self.retain(chunk);
        if let Some(stderr) = &self.verbose_stderr {
            stderr.write_all(chunk)?;
        }
        Ok(())
    }

    fn append_reason(&mut self, reason: &str) -> io::Result<()> {
        self.write_chunk(format!("\n{reason}\n").as_bytes())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.log_file.flush()
    }

    fn output_lossy(&mut self) -> String {
        String::from_utf8_lossy(self.output.make_contiguous()).into_owned()
    }

    fn retain(&mut self, chunk: &[u8]) {
        if chunk.len() >= CAPTURE_BYTES_MAX {
            self.output.clear();
            self.output
                .extend(&chunk[chunk.len() - CAPTURE_BYTES_MAX..]);
            return;
        }

        let overflow = self
            .output
            .len()
            .saturating_add(chunk.len())
            .saturating_sub(CAPTURE_BYTES_MAX);
        self.output.drain(..overflow);
        self.output.extend(chunk);
    }
}
