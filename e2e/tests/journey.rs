//! Generated host-workspace journey.

use std::{fs, path::Path};

use anyhow::{Result, ensure};
use serde_json::Value;
use xtask_kit_e2e::{
    host_repo::HostRepo,
    run::{self, CommandExecution},
};

#[test]
fn fresh_host_journey_runs_each_verb() -> Result<()> {
    let host = HostRepo::scaffold("xtask")?;
    let root = host.root();

    run::just(root, &["bootstrap"])?
        .expect_success()?
        .expect_result("bootstrap", "PASS")?;
    run::just(root, &["fmt-check"])?
        .expect_success()?
        .expect_result("fmt-check", "PASS")?;
    run::just(root, &["lint"])?
        .expect_success()?
        .expect_result("lint", "PASS")?;
    run::just(root, &["check"])?
        .expect_success()?
        .expect_result("check", "PASS")?;
    let human_test_run = run::just(root, &["test", "--all"])?.expect_success()?;
    assert_human_test_run(root, &human_test_run)?;
    let json_run =
        run::just(root, &["test", "--all", "--json", "--evidences"])?.expect_success()?;
    assert_json_evidence(root, &json_run)?;
    run::just(root, &["ship"])?
        .expect_success()?
        .expect_result("ship", "PASS")?;

    run::just(root, &["up"])?
        .expect_success()?
        .expect_result("up", "PASS")?;
    Ok(())
}

fn assert_human_test_run(root: &Path, test_run: &CommandExecution) -> Result<()> {
    ensure!(
        test_run.stdout.contains("## All Summary"),
        "missing all summary table:\n{}",
        test_run.stdout
    );
    ensure!(
        test_run.stdout.contains("logs .artifacts/logs/tests"),
        "missing test log footer:\n{}",
        test_run.stdout
    );
    ensure!(
        !test_run.stdout.contains("RESULT scope="),
        "test output contains a machine protocol line:\n{}",
        test_run.stdout
    );
    ensure!(
        !test_run.stdout.contains("all[unit,e2e]"),
        "test output contains progress:\n{}",
        test_run.stdout
    );
    ensure!(
        !test_run.stderr.contains("## All Summary"),
        "progress output contains a summary:\n{}",
        test_run.stderr
    );
    ensure!(
        !test_run.stderr.contains("logs .artifacts/logs/tests"),
        "progress output contains a log footer:\n{}",
        test_run.stderr
    );
    ensure!(
        !test_run.stderr.contains("RESULT scope="),
        "progress output contains a machine protocol line:\n{}",
        test_run.stderr
    );
    let progress_lines = test_run
        .stderr
        .lines()
        .filter(|line| line.starts_with("all["))
        .collect::<Vec<_>>();
    ensure!(
        progress_lines
            == [
                "all[unit,e2e] 0/2 estimating...",
                "all[unit,e2e] 1/2 estimating...",
                "all[unit,e2e] 2/2 estimating...",
                "all[unit,e2e] 2/2 pass",
            ],
        "unexpected progress lines: {progress_lines:?}"
    );
    ensure!(
        root.join(".artifacts/logs/tests/unit.log").is_file(),
        "missing unit log"
    );
    ensure!(
        root.join(".artifacts/logs/tests/e2e.log").is_file(),
        "missing e2e log"
    );
    ensure!(
        !root.join(".artifacts/logs/tests/all.log").exists(),
        "unexpected per-scope aggregate log"
    );
    ensure!(
        !root.join(".artifacts/logs/all.log").exists(),
        "unexpected legacy aggregate log"
    );

    Ok(())
}

fn assert_json_evidence(root: &Path, json_run: &CommandExecution) -> Result<()> {
    ensure!(
        json_run.stdout.starts_with('{'),
        "JSON output did not start with an object:\n{}",
        json_run.stdout
    );
    ensure!(
        !json_run.stdout.contains("## All Summary"),
        "JSON output contains a human summary:\n{}",
        json_run.stdout
    );
    ensure!(
        !json_run.stdout.contains('\u{1b}'),
        "JSON output contains ANSI escapes:\n{}",
        json_run.stdout
    );
    for forbidden in [
        "all[unit,e2e]",
        "## All Summary",
        "logs .artifacts/logs/tests",
        "RESULT",
        "\u{1b}",
    ] {
        ensure!(
            !json_run.stderr.contains(forbidden),
            "JSON stderr contains `{forbidden}`:\n{}",
            json_run.stderr
        );
    }
    let report: Value = serde_json::from_str(&json_run.stdout)?;
    ensure!(report["scope"] == "all", "unexpected JSON scope: {report}");
    ensure!(
        report["status"] == "pass",
        "unexpected JSON status: {report}"
    );
    let tests = report["tests"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("JSON report has no test array: {report}"))?;
    ensure!(tests.len() == 2, "unexpected JSON tests: {report}");
    for (test, name) in tests.iter().zip(["unit", "e2e"]) {
        ensure!(test["name"] == name, "unexpected JSON test order: {report}");
        ensure!(
            test["status"] == "pass",
            "unexpected JSON test status: {report}"
        );
        let expected_log = format!(".artifacts/logs/tests/{name}.log");
        ensure!(
            test["log"] == expected_log,
            "unexpected JSON log path: {report}"
        );
    }
    let evidence_report = fs::read(root.join(".artifacts/e2e/report.json"))?;
    ensure!(
        evidence_report == json_run.stdout.as_bytes(),
        "evidence report differs from JSON stdout"
    );
    run::run_in(root, "git", &["init", "--quiet"], &[])?.expect_success()?;
    let ignored = run::run_in(
        root,
        "git",
        &[
            "check-ignore",
            "--quiet",
            "--",
            ".artifacts/e2e/report.json",
        ],
        &[],
    )?;
    ensure!(
        ignored.succeeded,
        "generated host does not ignore test artifacts:\n{}",
        ignored.stderr
    );
    Ok(())
}
