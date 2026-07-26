use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

use crate::{
    Error, Run, Test,
    artifact_paths::ArtifactPaths,
    capture,
    output::SharedWriter,
    report::{self, CompletedRun, CompletedTest, Status},
};

const RECEIVE_POLL_INTERVAL: Duration = Duration::from_millis(250);

pub(super) fn execute(
    run: &Run,
    verbose_stderr: Option<&SharedWriter>,
    mut completed: impl FnMut(usize),
) -> Result<CompletedRun, Error> {
    let artifact_paths = ArtifactPaths::from_run(run)?;
    let logs_path = artifact_paths.logs_path();
    fs::create_dir_all(&logs_path).map_err(|error| Error::io("create", &logs_path, error))?;
    let artifact_paths_ref = &artifact_paths;

    let (outcomes, collection_error) = thread::scope(|scope| {
        let (sender, receiver) = mpsc::sync_channel(run.tests.len());
        let mut workers = Vec::with_capacity(run.tests.len());
        for (index, test) in run.tests.iter().enumerate() {
            let sender = sender.clone();
            let log_path = log_path(&logs_path, &test.label);
            let artifact_paths = artifact_paths_ref;
            let verbose_stderr = verbose_stderr.cloned();
            workers.push((
                index,
                scope.spawn(move || {
                    let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
                        execute_worker(run, test, artifact_paths, &log_path, verbose_stderr)
                    }))
                    .unwrap_or_else(|_| worker_panic(test, log_path));
                    let _ = sender.send((index, outcome));
                }),
            ));
        }
        drop(sender);

        let mut outcomes = (0..run.tests.len()).map(|_| None).collect::<Vec<_>>();
        let mut collection_error = None;
        let mut completed_count = 0;
        while completed_count < run.tests.len() {
            match receiver.recv_timeout(RECEIVE_POLL_INTERVAL) {
                Ok((index, outcome)) => {
                    if outcomes.get(index).is_none() || outcomes[index].is_some() {
                        collection_error.get_or_insert_with(|| {
                            Error::runner("duplicate or invalid test worker outcome")
                        });
                    } else {
                        outcomes[index] = Some(outcome);
                        completed_count += 1;
                    }
                    completed(completed_count);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => completed(completed_count),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }

        for (index, worker) in workers {
            if worker.join().is_err() {
                if outcomes[index].is_some() {
                    collection_error.get_or_insert_with(|| {
                        Error::runner("test worker panicked after reporting")
                    });
                } else {
                    outcomes[index] = Some(worker_panic(
                        &run.tests[index],
                        log_path(&logs_path, &run.tests[index].label),
                    ));
                    completed_count += 1;
                }
            }
        }
        completed(completed_count);

        (outcomes, collection_error)
    });

    if let Some(error) = collection_error {
        return Err(error);
    }

    let mut tests = Vec::with_capacity(outcomes.len());
    for outcome in outcomes {
        match outcome {
            Some(WorkerOutcome::Completed(test)) => tests.push(test),
            Some(WorkerOutcome::RunnerError(error)) => return Err(error),
            None => return Err(Error::runner("missing test worker outcome")),
        }
    }

    report::complete(run, &artifact_paths, tests)
}

fn execute_worker(
    run: &Run,
    test: &Test,
    artifact_paths: &ArtifactPaths,
    log_path: &Path,
    verbose_stderr: Option<SharedWriter>,
) -> WorkerOutcome {
    let log_file = match File::create(log_path) {
        Ok(log_file) => log_file,
        Err(error) => return WorkerOutcome::RunnerError(Error::io("create", log_path, error)),
    };

    WorkerOutcome::Completed(capture::capture(
        run,
        test,
        artifact_paths.evidence_path(),
        log_file,
        log_path.to_path_buf(),
        verbose_stderr,
    ))
}

fn worker_panic(test: &Test, log_path: PathBuf) -> WorkerOutcome {
    let reason = "test worker panicked";
    let _ = OpenOptions::new()
        .append(true)
        .open(&log_path)
        .and_then(|mut log_file| writeln!(log_file, "{reason}"));

    WorkerOutcome::Completed(CompletedTest {
        label: test.label.clone(),
        status: Status::Fail,
        summary: None,
        elapsed: Duration::ZERO,
        log_path,
        captured_output: reason.to_string(),
    })
}

fn log_path(logs_path: &Path, label: &str) -> PathBuf {
    logs_path.join(format!("{label}.log"))
}

enum WorkerOutcome {
    Completed(CompletedTest),
    RunnerError(Error),
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::io;
    use std::{
        env,
        ffi::OsStr,
        fs,
        io::Write,
        path::{Path, PathBuf},
        process::{self, Command},
        thread,
        time::{Duration, Instant},
    };

    #[cfg(unix)]
    use libc::{SIGKILL, kill, pid_t, setsid};
    use tempfile::{Builder, TempDir};

    use super::execute;
    use crate::{Run, TEST_EVIDENCES_OUTPUT_PATH_ENV, Test};

    const HELPER_BEHAVIOR_ENV: &str = "XTK_TEST_HELPER_BEHAVIOR";
    const HELPER_LABEL_ENV: &str = "XTK_TEST_HELPER_LABEL";
    const HELPER_PEER_LABEL_ENV: &str = "XTK_TEST_HELPER_PEER_LABEL";
    const HELPER_PID_PATH_ENV: &str = "XTK_TEST_HELPER_PID_PATH";
    const HELPER_READY_DIR_ENV: &str = "XTK_TEST_HELPER_READY_DIR";
    const BURST_BYTES: usize = 2 * 1024 * 1024 + 256 * 1024;
    const BURST_STDOUT_BYTE: u8 = b'X';
    const BURST_STDERR_BYTE: u8 = b'Y';

    #[test]
    fn workers_are_independent_and_ordered() {
        let temp = TempDir::new().unwrap();
        let artifact_root = temp.path().join(".artifacts");
        let evidence_root = temp.path().join("evidence");
        let ready_dir = temp.path().join("ready");
        fs::create_dir_all(&ready_dir).unwrap();

        let run = Run::new(
            "all",
            [
                ready_test("alpha", "beta", &ready_dir),
                ready_test("beta", "alpha", &ready_dir),
                helper_test("failure", "failure"),
                helper_test("evidence", "evidence").accepts_evidences(),
            ],
        )
        .artifacts_path(&artifact_root)
        .evidences_output_path(Some(evidence_root.clone()));

        let completed = execute(&run, None, |_| {}).unwrap();
        let report = serde_json::from_slice::<serde_json::Value>(&completed.json).unwrap();
        let tests = report["tests"].as_array().unwrap();

        assert_eq!(report["status"], "fail");
        assert_eq!(tests[0]["name"], "alpha");
        assert_eq!(tests[0]["status"], "pass");
        assert_eq!(tests[1]["name"], "beta");
        assert_eq!(tests[1]["status"], "pass");
        assert_eq!(tests[2]["name"], "failure");
        assert_eq!(tests[2]["status"], "fail");
        assert_eq!(tests[3]["name"], "evidence");
        assert_eq!(tests[3]["status"], "pass");

        let logs = artifact_root.join("logs/tests");
        let log_paths =
            ["alpha", "beta", "failure", "evidence"].map(|label| logs.join(format!("{label}.log")));
        assert!(log_paths.iter().all(|path| path.is_file()));
        assert_eq!(
            log_paths
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            log_paths.len()
        );

        let alpha_log = fs::read_to_string(&log_paths[0]).unwrap();
        let evidence_log = fs::read_to_string(&log_paths[3]).unwrap();
        assert!(alpha_log.contains("evidence=absent"));
        assert!(evidence_log.contains(&format!("evidence={}", evidence_root.display())));

        let evidence_report = evidence_root.join("report.json");
        assert_eq!(fs::read(evidence_report).unwrap(), completed.json);
    }

    #[test]
    fn timeout_terminates_the_worker_group() {
        let temp = TempDir::new().unwrap();
        let artifact_root = temp.path().join(".artifacts");
        let run = Run::new(
            "timeout",
            [helper_test("timeout", "sleep").timeout(Duration::from_millis(100))],
        )
        .artifacts_path(&artifact_root);

        let started = Instant::now();
        let completed = execute(&run, None, |_| {}).unwrap();
        let elapsed = started.elapsed();
        let report = serde_json::from_slice::<serde_json::Value>(&completed.json).unwrap();
        let log = fs::read_to_string(artifact_root.join("logs/tests/timeout.log")).unwrap();

        assert!(elapsed < Duration::from_secs(5));
        assert_eq!(report["status"], "fail");
        assert_eq!(report["tests"][0]["status"], "fail");
        assert!(log.contains("timed out"));
    }

    #[test]
    fn leader_exit_terminates_descendant_that_retains_output() {
        let temp = TempDir::new().unwrap();
        let artifact_root = temp.path().join(".artifacts");
        let descendant_pid_path = temp.path().join("descendant.pid");
        let run = Run::new(
            "descendant",
            [helper_test("descendant", "spawn-descendant")
                .env(HELPER_PID_PATH_ENV, descendant_pid_path.as_os_str())
                .timeout(Duration::from_millis(100))],
        )
        .artifacts_path(&artifact_root);

        let started = Instant::now();
        let completed = execute(&run, None, |_| {}).unwrap();
        let elapsed = started.elapsed();
        let report = serde_json::from_slice::<serde_json::Value>(&completed.json).unwrap();
        let log = fs::read_to_string(artifact_root.join("logs/tests/descendant.log")).unwrap();

        assert!(descendant_pid_path.is_file());
        #[cfg(unix)]
        assert!(
            process_is_gone(read_process_id(&descendant_pid_path)),
            "runner returned while the descendant was still present"
        );
        assert!(elapsed < Duration::from_secs(5));
        assert_eq!(report["status"], "pass");
        assert_eq!(report["tests"][0]["status"], "pass");
        assert!(!log.contains("timed out"));
    }

    #[test]
    fn successful_burst_keeps_complete_log() {
        let temp = TempDir::new().unwrap();
        let artifact_root = temp.path().join(".artifacts");
        let run = Run::new("burst", [helper_test("burst", "burst-output")])
            .artifacts_path(&artifact_root);

        let completed = execute(&run, None, |_| {}).unwrap();
        let report = serde_json::from_slice::<serde_json::Value>(&completed.json).unwrap();
        let log = fs::read(artifact_root.join("logs/tests/burst.log")).unwrap();

        assert_eq!(report["status"], "pass");
        assert_eq!(report["tests"][0]["status"], "pass");
        let stdout_burst = burst_segment(
            b"stdout-burst-start\n",
            BURST_STDOUT_BYTE,
            b"\nstdout-burst-end\n",
        );
        let stderr_burst = burst_segment(
            b"stderr-burst-start\n",
            BURST_STDERR_BYTE,
            b"\nstderr-burst-end\n",
        );
        assert!(
            log.len() >= stdout_burst.len() + stderr_burst.len(),
            "log did not retain every burst byte"
        );
        assert!(
            log.windows(stdout_burst.len())
                .any(|chunk| chunk == stdout_burst.as_slice())
        );
        assert!(
            log.windows(stderr_burst.len())
                .any(|chunk| chunk == stderr_burst.as_slice())
        );
        assert_eq!(completed.tests[0].captured_output.len(), 1024 * 1024);
    }

    #[cfg(unix)]
    #[test]
    fn timeout_returns_when_descendant_escapes_the_process_group() {
        let temp = TempDir::new().unwrap();
        let artifact_root = temp.path().join(".artifacts");
        let descendant_pid_path = temp.path().join("escaped-descendant.pid");
        let run = Run::new(
            "escaped-descendant",
            [
                helper_test("escaped-descendant", "spawn-escaped-descendant")
                    .env(HELPER_PID_PATH_ENV, descendant_pid_path.as_os_str())
                    .timeout(Duration::from_millis(100)),
            ],
        )
        .artifacts_path(&artifact_root);

        let started = Instant::now();
        let completed = execute(&run, None, |_| {}).unwrap();
        let elapsed = started.elapsed();
        let escaped_process = EscapedProcess::from_pid_file(&descendant_pid_path);
        let report = serde_json::from_slice::<serde_json::Value>(&completed.json).unwrap();
        let log =
            fs::read_to_string(artifact_root.join("logs/tests/escaped-descendant.log")).unwrap();

        assert!(elapsed < Duration::from_secs(2));
        assert!(escaped_process.is_running());
        assert_eq!(report["status"], "fail");
        assert_eq!(report["tests"][0]["status"], "fail");
        assert!(log.contains("timed out"));

        drop(escaped_process);
    }

    #[test]
    fn resolves_evidence_and_log_paths_from_the_runner_directory() {
        let runner_path = env::current_dir().unwrap();
        let temp = Builder::new()
            .prefix("xtk-test-")
            .tempdir_in(&runner_path)
            .unwrap();
        let temp_name = temp.path().file_name().unwrap().to_os_string();
        let artifact_relative_path = PathBuf::from(&temp_name).join(".artifacts");
        let artifact_root = runner_path.join(&artifact_relative_path);
        let evidence_relative_path = PathBuf::from(&temp_name).join("evidence");
        let evidence_path = runner_path.join(&evidence_relative_path);
        let worker_path = temp.path().join("worker");
        fs::create_dir_all(&worker_path).unwrap();

        let run = Run::new(
            "evidence",
            [helper_test("evidence", "evidence")
                .accepts_evidences()
                .current_dir(&worker_path)],
        )
        .artifacts_path(artifact_relative_path)
        .evidences_output_path(Some(evidence_relative_path));

        let completed = execute(&run, None, |_| {}).unwrap();
        let report = serde_json::from_slice::<serde_json::Value>(&completed.json).unwrap();
        let log = fs::read_to_string(artifact_root.join("logs/tests/evidence.log")).unwrap();

        assert!(log.contains(&format!("evidence={}", evidence_path.display())));
        assert_eq!(
            fs::read(evidence_path.join("report.json")).unwrap(),
            completed.json
        );
        assert_eq!(
            report["tests"][0]["log"],
            format!(
                "{}/.artifacts/logs/tests/evidence.log",
                temp_name.to_string_lossy()
            )
        );
    }

    #[test]
    fn worker_entrypoint() {
        let Some(behavior) = env::var_os(HELPER_BEHAVIOR_ENV) else {
            return;
        };

        match behavior.to_string_lossy().as_ref() {
            "ready" => ready_worker(),
            "failure" => process::exit(1),
            "evidence" => print_evidence_path(),
            "sleep" => sleep_worker(),
            "spawn-descendant" => spawn_descendant_worker(),
            "burst-output" => burst_output_worker(),
            "spawn-escaped-descendant" => {
                #[cfg(unix)]
                spawn_escaped_descendant_worker();
                #[cfg(not(unix))]
                panic!("spawn-escaped-descendant requires Unix");
            }
            other => panic!("unknown helper behavior: {other}"),
        }
    }

    fn ready_test(label: &str, peer_label: &str, ready_dir: &Path) -> Test {
        helper_test(label, "ready")
            .env(HELPER_LABEL_ENV, label)
            .env(HELPER_PEER_LABEL_ENV, peer_label)
            .env(HELPER_READY_DIR_ENV, ready_dir.as_os_str())
    }

    fn helper_test(label: &str, behavior: &str) -> Test {
        Test::new(label, env::current_exe().unwrap().into_os_string())
            .args(["--exact", "engine::tests::worker_entrypoint", "--nocapture"])
            .env(HELPER_BEHAVIOR_ENV, behavior)
    }

    fn ready_worker() {
        let label = env::var_os(HELPER_LABEL_ENV).unwrap();
        let peer_label = env::var_os(HELPER_PEER_LABEL_ENV).unwrap();
        let ready_dir = PathBuf::from(env::var_os(HELPER_READY_DIR_ENV).unwrap());
        fs::write(ready_dir.join(&label), b"ready").unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        while !ready_dir.join(&peer_label).is_file() {
            assert!(Instant::now() < deadline, "peer worker did not start");
            thread::sleep(Duration::from_millis(10));
        }

        print_evidence_path();
    }

    #[allow(
        clippy::zombie_processes,
        reason = "The test needs the leader to leave its descendant running."
    )]
    fn spawn_descendant_worker() {
        let descendant_pid_path = PathBuf::from(env::var_os(HELPER_PID_PATH_ENV).unwrap());
        let _descendant = Command::new(env::current_exe().unwrap())
            .args(["--exact", "engine::tests::worker_entrypoint", "--nocapture"])
            .env(HELPER_BEHAVIOR_ENV, "sleep")
            .env(HELPER_PID_PATH_ENV, &descendant_pid_path)
            .spawn()
            .unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        while !descendant_pid_path.is_file() {
            assert!(Instant::now() < deadline, "descendant did not start");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[cfg(unix)]
    #[allow(
        clippy::zombie_processes,
        reason = "The test needs the leader to leave its descendant running."
    )]
    fn spawn_escaped_descendant_worker() {
        use std::os::unix::process::CommandExt;

        let descendant_pid_path = PathBuf::from(env::var_os(HELPER_PID_PATH_ENV).unwrap());
        let mut command = Command::new(env::current_exe().unwrap());
        command
            .args(["--exact", "engine::tests::worker_entrypoint", "--nocapture"])
            .env(HELPER_BEHAVIOR_ENV, "sleep")
            .env(HELPER_PID_PATH_ENV, &descendant_pid_path);
        unsafe {
            command.pre_exec(|| {
                if setsid() == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let _descendant = command.spawn().unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        while !descendant_pid_path.is_file() {
            assert!(
                Instant::now() < deadline,
                "escaped descendant did not start"
            );
            thread::sleep(Duration::from_millis(10));
        }
        thread::sleep(Duration::from_secs(10));
    }

    fn sleep_worker() {
        if let Some(descendant_pid_path) = env::var_os(HELPER_PID_PATH_ENV) {
            fs::write(descendant_pid_path, process::id().to_string()).unwrap();
        }
        thread::sleep(Duration::from_secs(10));
    }

    fn burst_output_worker() {
        let stdout = vec![BURST_STDOUT_BYTE; BURST_BYTES];
        let stderr = vec![BURST_STDERR_BYTE; BURST_BYTES];
        let mut stdout_writer = std::io::stdout().lock();
        let mut stderr_writer = std::io::stderr().lock();

        stdout_writer.write_all(b"stdout-burst-start\n").unwrap();
        stdout_writer.write_all(&stdout).unwrap();
        stdout_writer.write_all(b"\nstdout-burst-end\n").unwrap();
        stdout_writer.flush().unwrap();
        stderr_writer.write_all(b"stderr-burst-start\n").unwrap();
        stderr_writer.write_all(&stderr).unwrap();
        stderr_writer.write_all(b"\nstderr-burst-end\n").unwrap();
        stderr_writer.flush().unwrap();
    }

    fn print_evidence_path() {
        let configured_evidence_path = env::var_os(TEST_EVIDENCES_OUTPUT_PATH_ENV);
        let evidence_path = configured_evidence_path
            .as_deref()
            .unwrap_or(OsStr::new("absent"));
        println!("evidence={}", evidence_path.to_string_lossy());
    }

    fn burst_segment(start: &[u8], byte: u8, end: &[u8]) -> Vec<u8> {
        let mut segment = Vec::with_capacity(start.len() + BURST_BYTES + end.len());
        segment.extend_from_slice(start);
        segment.resize(start.len() + BURST_BYTES, byte);
        segment.extend_from_slice(end);
        segment
    }

    #[cfg(unix)]
    struct EscapedProcess(pid_t);

    #[cfg(unix)]
    impl EscapedProcess {
        fn from_pid_file(path: &Path) -> Self {
            Self(read_process_id(path))
        }

        fn is_running(&self) -> bool {
            process_is_present(self.0)
        }
    }

    #[cfg(unix)]
    fn read_process_id(path: &Path) -> pid_t {
        fs::read_to_string(path).unwrap().trim().parse().unwrap()
    }

    #[cfg(unix)]
    fn process_is_present(pid: pid_t) -> bool {
        unsafe { kill(pid, 0) == 0 }
    }

    #[cfg(unix)]
    fn process_is_gone(pid: pid_t) -> bool {
        if process_is_present(pid) {
            return false;
        }

        io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    }

    #[cfg(unix)]
    impl Drop for EscapedProcess {
        fn drop(&mut self) {
            unsafe {
                kill(self.0, SIGKILL);
            }
        }
    }
}
