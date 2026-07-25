//! Generated host-workspace journey.

use anyhow::{Result, ensure};
use xtask_kit_e2e::{host_repo::HostRepo, run};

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
    let test_run = run::just(root, &["test"])?
        .expect_success()?
        .expect_result("test", "PASS")?;
    ensure!(
        test_run.stdout.contains("## Test Summary"),
        "missing test summary table:\n{}",
        test_run.stdout
    );
    let test_log = root.join("target/xtask/logs/test.log");
    ensure!(
        test_log.is_file(),
        "missing captured test log at {}",
        test_log.display()
    );
    run::just(root, &["test", "--e2e"])?
        .expect_success()?
        .expect_result("e2e", "PASS")?;
    let all_run = run::just(root, &["test", "--all"])?
        .expect_success()?
        .expect_result("all", "PASS")?;
    ensure!(
        all_run.stdout.contains("## All Summary"),
        "missing all summary table:\n{}",
        all_run.stdout
    );
    ensure!(
        all_run.stdout.matches("RESULT scope=").count() == 1,
        "expected one result line:\n{}",
        all_run.stdout
    );
    let all_log = root.join("target/xtask/logs/all.log");
    ensure!(
        all_log.is_file(),
        "missing captured all log at {}",
        all_log.display()
    );
    run::just(root, &["ship"])?
        .expect_success()?
        .expect_result("ship", "PASS")?;

    run::just(root, &["up"])?
        .expect_success()?
        .expect_result("up", "PASS")?;
    Ok(())
}
