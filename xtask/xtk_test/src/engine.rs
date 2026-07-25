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
    Error, Run, Test, capture,
    report::{self, CompletedRun, CompletedTest, Status},
};

const RECEIVE_POLL_INTERVAL: Duration = Duration::from_millis(250);

pub(super) fn execute(run: &Run, completed: impl Fn(usize)) -> Result<CompletedRun, Error> {
    let logs_path = run.artifacts_path.join("logs/tests");
    fs::create_dir_all(&logs_path).map_err(|error| Error::io("create", &logs_path, error))?;

    let (outcomes, collection_error) = thread::scope(|scope| {
        let (sender, receiver) = mpsc::sync_channel(run.tests.len());
        let mut workers = Vec::with_capacity(run.tests.len());
        for (index, test) in run.tests.iter().enumerate() {
            let sender = sender.clone();
            let log_path = log_path(&logs_path, &test.label);
            workers.push((
                index,
                scope.spawn(move || {
                    let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
                        execute_worker(run, test, &log_path)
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

    report::complete(run, tests)
}

fn execute_worker(run: &Run, test: &Test, log_path: &Path) -> WorkerOutcome {
    let log_file = match File::create(log_path) {
        Ok(log_file) => log_file,
        Err(error) => return WorkerOutcome::RunnerError(Error::io("create", log_path, error)),
    };

    WorkerOutcome::Completed(capture::capture(
        run,
        test,
        log_file,
        log_path.to_path_buf(),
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
    use std::{
        env,
        ffi::OsStr,
        fs,
        path::{Path, PathBuf},
        process, thread,
        time::{Duration, Instant},
    };

    use tempfile::TempDir;

    use super::execute;
    use crate::{Run, TEST_EVIDENCES_OUTPUT_PATH_ENV, Test};

    const HELPER_BEHAVIOR_ENV: &str = "XTK_TEST_HELPER_BEHAVIOR";
    const HELPER_LABEL_ENV: &str = "XTK_TEST_HELPER_LABEL";
    const HELPER_PEER_LABEL_ENV: &str = "XTK_TEST_HELPER_PEER_LABEL";
    const HELPER_READY_DIR_ENV: &str = "XTK_TEST_HELPER_READY_DIR";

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

        let completed = execute(&run, |_| {}).unwrap();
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
        let completed = execute(&run, |_| {}).unwrap();
        let elapsed = started.elapsed();
        let report = serde_json::from_slice::<serde_json::Value>(&completed.json).unwrap();
        let log = fs::read_to_string(artifact_root.join("logs/tests/timeout.log")).unwrap();

        assert!(elapsed < Duration::from_secs(5));
        assert_eq!(report["status"], "fail");
        assert_eq!(report["tests"][0]["status"], "fail");
        assert!(log.contains("timed out"));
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
            "sleep" => thread::sleep(Duration::from_secs(10)),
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

    fn print_evidence_path() {
        let configured_evidence_path = env::var_os(TEST_EVIDENCES_OUTPUT_PATH_ENV);
        let evidence_path = configured_evidence_path
            .as_deref()
            .unwrap_or(OsStr::new("absent"));
        println!("evidence={}", evidence_path.to_string_lossy());
    }
}
