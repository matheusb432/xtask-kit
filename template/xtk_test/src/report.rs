use std::{fs, path::PathBuf, time::Duration};

use serde::Serialize;

use crate::{Error, Run, artifact_paths::ArtifactPaths};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Status {
    Pass,
    Fail,
}

pub(super) struct CompletedTest {
    pub(super) label: String,
    pub(super) status: Status,
    pub(super) summary: Option<String>,
    pub(super) elapsed: Duration,
    pub(super) log_path: PathBuf,
    pub(super) captured_output: String,
}

pub(super) struct CompletedRun {
    pub(super) status: Status,
    pub(super) tests: Vec<CompletedTest>,
    pub(super) json: Vec<u8>,
}

impl CompletedRun {
    pub(super) fn result(&self) -> Result<(), Error> {
        let failed = self
            .tests
            .iter()
            .filter(|test| test.status == Status::Fail)
            .count();
        if failed == 0 {
            Ok(())
        } else {
            Err(Error::tests_failed(failed))
        }
    }
}

#[derive(Serialize)]
struct Report {
    scope: String,
    status: Status,
    tests: Vec<TestReport>,
}

#[derive(Serialize)]
struct TestReport {
    name: String,
    status: Status,
    summary: Option<String>,
    elapsed_ms: u64,
    log: String,
}

pub(super) fn complete(
    run: &Run,
    artifact_paths: &ArtifactPaths,
    tests: Vec<CompletedTest>,
) -> Result<CompletedRun, Error> {
    let status = overall_status(&tests);
    let report_tests = tests
        .iter()
        .map(|test| {
            Ok(TestReport {
                name: test.label.clone(),
                status: test.status,
                summary: test.summary.clone(),
                elapsed_ms: elapsed_ms(test.elapsed),
                log: artifact_paths.report_log_path(&test.log_path)?,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let report = Report {
        scope: run.scope.clone(),
        status,
        tests: report_tests,
    };
    let mut json = serde_json::to_vec_pretty(&report)
        .map_err(|error| Error::runner(format!("serialize test report: {error}")))?;
    json.push(b'\n');

    if let Some(evidence_path) = artifact_paths.evidence_path() {
        fs::create_dir_all(evidence_path)
            .map_err(|error| Error::io("create", evidence_path, error))?;
        let report_path = evidence_path.join("report.json");
        fs::write(&report_path, &json).map_err(|error| Error::io("write", report_path, error))?;
    }

    Ok(CompletedRun {
        status,
        tests,
        json,
    })
}

fn overall_status(tests: &[CompletedTest]) -> Status {
    if tests.iter().all(|test| test.status == Status::Pass) {
        Status::Pass
    } else {
        Status::Fail
    }
}

fn elapsed_ms(elapsed: Duration) -> u64 {
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}
