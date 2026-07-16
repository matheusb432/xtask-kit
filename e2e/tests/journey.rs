//! Generated host-workspace journey.

use anyhow::Result;
use xtask_kit_e2e::{host_repo::HostRepo, run};

#[test]
fn fresh_host_journey_boots_tests_and_serves() -> Result<()> {
    let host = HostRepo::scaffold("xtask")?;
    let root = host.root();

    run::just(root, &["bootstrap"])?
        .expect_success()?
        .expect_result("bootstrap", "PASS")?;
    run::just(root, &["fmt-check"])?
        .expect_success()?
        .expect_result("fmt-check", "PASS")?;
    run::just(root, &["test"])?
        .expect_success()?
        .expect_result("test", "PASS")?;
    run::just(root, &["ship"])?
        .expect_success()?
        .expect_result("ship", "PASS")?;

    let conflict = run::just(root, &["test", "--e2e", "--all"])?;
    assert!(!conflict.succeeded, "conflicting scopes must fail");
    assert!(conflict.stderr.contains("cannot be used with"));
    let invalid = run::just(root, &["test", "--scope", "bogus"])?;
    assert!(!invalid.succeeded, "an unknown scope must fail");
    assert!(invalid.stderr.contains("invalid value"));

    host.wire_up_to_application()?;
    let up = run::just(root, &["up"])?
        .expect_success()?
        .expect_result("up", "PASS")?;
    assert!(
        up.stdout.contains("app serving (simulated)"),
        "the app's output must surface through `just up`:\n{}",
        up.stdout
    );
    Ok(())
}
