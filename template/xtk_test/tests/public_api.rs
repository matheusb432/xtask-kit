use std::{ffi::OsString, path::PathBuf, time::Duration};

use tempfile::TempDir;
use xtk_test::{Run, SummaryParser, TEST_EVIDENCES_OUTPUT_PATH_ENV, Test, summary};

#[test]
fn exposes_concrete_composable_builders() {
    let parser: SummaryParser = summary::cargo;
    let test = Test::new("unit", "cargo")
        .arg("test")
        .args(["-p", "xtk_test"])
        .verbose_arguments(["--", "--nocapture"])
        .current_dir(".")
        .env("RUST_BACKTRACE", "1")
        .summary_parser(parser)
        .accepts_evidences()
        .timeout(Duration::from_secs(1));

    let _ = Run::new("test", [test])
        .verbose(true)
        .json(true)
        .artifacts_path(PathBuf::from(".artifacts"))
        .evidences_output_path(Some(PathBuf::from(".artifacts/e2e")))
        .evidences_from_cargo_manifest(false, "not TOML")
        .unwrap();

    assert_eq!(TEST_EVIDENCES_OUTPUT_PATH_ENV, "TEST_EVIDENCES_OUTPUT_PATH");
}

#[test]
fn executes_a_test_and_writes_its_independent_log() {
    let artifacts = TempDir::new().unwrap();
    let cargo = OsString::from(env!("CARGO"));

    Run::new("unit", [Test::new("unit", cargo).arg("--version")])
        .artifacts_path(artifacts.path())
        .execute()
        .unwrap();

    assert!(artifacts.path().join("logs/tests/unit.log").is_file());
}
