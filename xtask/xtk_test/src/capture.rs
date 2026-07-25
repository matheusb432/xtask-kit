use std::{
    collections::VecDeque,
    fmt::Write as FmtWrite,
    fs::File,
    io::{self, Read, Write},
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

use command_group::{CommandGroup, GroupChild};

use crate::{
    Run, TEST_EVIDENCES_OUTPUT_PATH_ENV, Test,
    report::{CompletedTest, Status},
};

const CAPTURE_BYTES_MAX: usize = 1024 * 1024;
const CHILD_POLL_INTERVAL: Duration = Duration::from_millis(20);
const READ_BUFFER_BYTES: usize = 8 * 1024;

pub(super) fn capture(
    run: &Run,
    test: &Test,
    evidence_path: Option<&Path>,
    log_file: File,
    log_path: PathBuf,
) -> CompletedTest {
    let started = Instant::now();
    let sink = Arc::new(Mutex::new(CaptureSink::new(
        log_file,
        run.verbose && !run.json,
    )));
    let mut command = command(run, test, evidence_path);
    let mut child = match command.group_spawn() {
        Ok(child) => child,
        Err(error) => {
            let reason = format!("failed to spawn test process: {error}");
            return failed_test(test, log_path, started, &sink, &reason);
        }
    };

    let stdout = child.inner().stdout.take();
    let stderr = child.inner().stderr.take();
    let (Some(stdout), Some(stderr)) = (stdout, stderr) else {
        let mut reason = "failed to capture test process output".to_string();
        if let Err(error) = terminate_group(&mut child) {
            let _ = write!(reason, "; {error}");
        }
        return failed_test(test, log_path, started, &sink, &reason);
    };

    let (wait_result, stdout_result, stderr_result) = thread::scope(|scope| {
        let (reader_sender, reader_receiver) = mpsc::sync_channel(2);
        let stdout_sink = Arc::clone(&sink);
        let stderr_sink = Arc::clone(&sink);
        let stdout_sender = reader_sender.clone();
        let stderr_sender = reader_sender.clone();
        let stdout_reader = scope.spawn(move || {
            let result = read_stream(stdout, &stdout_sink);
            let _ = stdout_sender.send(());
            result
        });
        let stderr_reader = scope.spawn(move || {
            let result = read_stream(stderr, &stderr_sink);
            let _ = stderr_sender.send(());
            result
        });
        drop(reader_sender);
        let wait_result = wait_for_lifecycle(&mut child, test.timeout, &reader_receiver);
        let stdout_result = reader_result(stdout_reader.join(), "stdout");
        let stderr_result = reader_result(stderr_reader.join(), "stderr");

        (wait_result, stdout_result, stderr_result)
    });

    let mut status = Status::Pass;
    match wait_result {
        WaitResult::Exited(exit_status) if exit_status.success() => {}
        WaitResult::Exited(exit_status) => {
            status = Status::Fail;
            record_failure(
                &sink,
                &format!("test process exited unsuccessfully: {exit_status}"),
            );
        }
        WaitResult::TimedOut => {
            status = Status::Fail;
            record_failure(&sink, "test process timed out");
        }
        WaitResult::Failed(reason) => {
            status = Status::Fail;
            record_failure(&sink, &reason);
        }
    }

    for result in [stdout_result, stderr_result] {
        if let Err(reason) = result {
            status = Status::Fail;
            record_failure(&sink, &reason);
        }
    }

    let mut captured_output = match captured_output(&sink) {
        Ok(output) => output,
        Err(reason) => {
            status = Status::Fail;
            record_failure(&sink, &reason);
            captured_output_lossy(&sink)
        }
    };

    let summary = match test.summary_parser {
        Some(parser) => {
            if let Ok(summary) = panic::catch_unwind(AssertUnwindSafe(|| parser(&captured_output)))
            {
                summary
            } else {
                status = Status::Fail;
                record_failure(&sink, "test summary parser panicked");
                captured_output = captured_output_lossy(&sink);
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

fn command(run: &Run, test: &Test, evidence_path: Option<&Path>) -> Command {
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

    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn failed_test(
    test: &Test,
    log_path: PathBuf,
    started: Instant,
    sink: &Arc<Mutex<CaptureSink>>,
    reason: &str,
) -> CompletedTest {
    record_failure(sink, reason);
    let captured_output = captured_output(sink).unwrap_or_else(|_| captured_output_lossy(sink));

    CompletedTest {
        label: test.label.clone(),
        status: Status::Fail,
        summary: None,
        elapsed: started.elapsed(),
        log_path,
        captured_output,
    }
}

fn wait_for_lifecycle(
    child: &mut GroupChild,
    timeout: Duration,
    reader_receiver: &mpsc::Receiver<()>,
) -> WaitResult {
    let started = Instant::now();
    let Some(deadline) = started.checked_add(timeout) else {
        return terminate_after_failure(
            child,
            reader_receiver,
            0,
            "test timeout exceeds the supported clock range".into(),
        );
    };
    let mut child_exit_status = None;
    let mut poll_count = 0;
    let poll_count_max = poll_count_max(timeout);
    let mut reader_count = 0;
    let mut next_poll_at = started;

    loop {
        let now = Instant::now();
        if child_exit_status.is_none() && poll_count < poll_count_max && now >= next_poll_at {
            match child.try_wait() {
                Ok(Some(exit_status)) => child_exit_status = Some(exit_status),
                Ok(None) => {}
                Err(error) => {
                    return terminate_after_failure(
                        child,
                        reader_receiver,
                        reader_count,
                        format!("failed to poll test process: {error}"),
                    );
                }
            }
            poll_count += 1;
            next_poll_at = now.checked_add(CHILD_POLL_INTERVAL).unwrap_or(deadline);
        }

        if let Some(exit_status) = child_exit_status
            && reader_count == 2
        {
            return WaitResult::Exited(exit_status);
        }

        let now = Instant::now();
        if now >= deadline {
            return terminate_after_timeout(child, reader_receiver, reader_count);
        }

        let wake_at = if child_exit_status.is_none() && poll_count < poll_count_max {
            next_poll_at.min(deadline)
        } else {
            deadline
        };
        let wait = wake_at.saturating_duration_since(now);
        if wait.is_zero() {
            continue;
        }
        if reader_count == 2 {
            thread::sleep(wait.min(CHILD_POLL_INTERVAL));
            continue;
        }

        match reader_receiver.recv_timeout(wait) {
            Ok(()) => reader_count += 1,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return terminate_after_failure(
                    child,
                    reader_receiver,
                    reader_count,
                    "test output readers disconnected".into(),
                );
            }
        }
    }
}

fn poll_count_max(timeout: Duration) -> u128 {
    timeout
        .as_nanos()
        .div_ceil(CHILD_POLL_INTERVAL.as_nanos())
        .saturating_add(1)
}

fn terminate_after_timeout(
    child: &mut GroupChild,
    reader_receiver: &mpsc::Receiver<()>,
    reader_count: usize,
) -> WaitResult {
    match terminate_and_wait_for_readers(child, reader_receiver, reader_count) {
        Ok(()) => WaitResult::TimedOut,
        Err(error) => WaitResult::Failed(format!("test process timed out; {error}")),
    }
}

fn terminate_after_failure(
    child: &mut GroupChild,
    reader_receiver: &mpsc::Receiver<()>,
    reader_count: usize,
    reason: String,
) -> WaitResult {
    match terminate_and_wait_for_readers(child, reader_receiver, reader_count) {
        Ok(()) => WaitResult::Failed(reason),
        Err(error) => WaitResult::Failed(format!("{reason}; {error}")),
    }
}

fn terminate_and_wait_for_readers(
    child: &mut GroupChild,
    reader_receiver: &mpsc::Receiver<()>,
    reader_count: usize,
) -> Result<(), String> {
    let termination = terminate_group(child);
    let readers = wait_for_readers(reader_receiver, reader_count);

    match (termination, readers) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
        (Err(termination), Err(readers)) => Err(format!("{termination}; {readers}")),
    }
}

fn terminate_group(child: &mut GroupChild) -> Result<(), String> {
    let kill_error = match child.kill() {
        Ok(()) => None,
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => None,
        Err(error) => Some(format!("failed to terminate test process group: {error}")),
    };
    let wait_error = child
        .wait()
        .map(drop)
        .err()
        .map(|error| format!("failed to wait for test process group: {error}"));

    match (kill_error, wait_error) {
        (None, None) => Ok(()),
        (Some(error), None) | (None, Some(error)) => Err(error),
        (Some(kill), Some(wait)) => Err(format!("{kill}; {wait}")),
    }
}

fn wait_for_readers(
    reader_receiver: &mpsc::Receiver<()>,
    mut reader_count: usize,
) -> Result<(), String> {
    while reader_count < 2 {
        match reader_receiver.recv_timeout(CHILD_POLL_INTERVAL) {
            Ok(()) => reader_count += 1,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("test output readers disconnected".into());
            }
        }
    }
    Ok(())
}

fn reader_result(result: thread::Result<io::Result<()>>, stream: &str) -> Result<(), String> {
    result
        .map_err(|_| format!("{stream} reader panicked"))?
        .map_err(|error| format!("failed to read test {stream}: {error}"))
}

fn read_stream(mut stream: impl Read, sink: &Mutex<CaptureSink>) -> io::Result<()> {
    let mut buffer = [0; READ_BUFFER_BYTES];
    loop {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            return Ok(());
        }

        let mut sink = sink
            .lock()
            .map_err(|_| io::Error::other("test output capture is poisoned"))?;
        sink.write_chunk(&buffer[..read])?;
    }
}

fn record_failure(sink: &Arc<Mutex<CaptureSink>>, reason: &str) {
    let _ = append_reason(sink, reason);
}

fn append_reason(sink: &Arc<Mutex<CaptureSink>>, reason: &str) -> io::Result<()> {
    let mut sink = sink
        .lock()
        .map_err(|_| io::Error::other("test output capture is poisoned"))?;
    sink.append_reason(reason)
}

fn captured_output(sink: &Arc<Mutex<CaptureSink>>) -> Result<String, String> {
    let mut sink = sink
        .lock()
        .map_err(|_| "test output capture is poisoned".to_string())?;
    sink.flush()
        .map_err(|error| format!("failed to flush test log: {error}"))?;
    Ok(sink.output_lossy())
}

fn captured_output_lossy(sink: &Arc<Mutex<CaptureSink>>) -> String {
    sink.lock().map_or_else(
        |_| "test output capture is unavailable".to_string(),
        |mut sink| sink.output_lossy(),
    )
}

enum WaitResult {
    Exited(ExitStatus),
    TimedOut,
    Failed(String),
}

struct CaptureSink {
    log_file: File,
    output: VecDeque<u8>,
    verbose: bool,
}

impl CaptureSink {
    fn new(log_file: File, verbose: bool) -> Self {
        Self {
            log_file,
            output: VecDeque::with_capacity(CAPTURE_BYTES_MAX),
            verbose,
        }
    }

    fn write_chunk(&mut self, chunk: &[u8]) -> io::Result<()> {
        self.log_file.write_all(chunk)?;
        self.retain(chunk);
        if self.verbose {
            io::stderr().write_all(chunk)?;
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
