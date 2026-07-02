//! The fresh-host journey the READMEs promise: generate → wire (workspace member + snippet
//! paste) → `just bootstrap` → canonical verbs → the app actually launches through `up`.

use anyhow::Result;
use xtask_kit_e2e::{host_repo::HostRepo, run};

#[test]
fn fresh_host_journey_boots_tests_and_serves() -> Result<()> {
    let host = HostRepo::scaffold("xtask")?;
    let root = host.root();

    run::just(root, &["bootstrap"])?
        .expect_success()?
        .expect_result("bootstrap", "PASS")?;
    // A fresh host has no formatter markers: fmt-check must pass with zero extra setup.
    run::just(root, &["fmt-check"])?
        .expect_success()?
        .expect_result("fmt-check", "PASS")?;
    run::just(root, &["test"])?
        .expect_success()?
        .expect_result("test", "PASS")?;
    run::just(root, &["ship"])?
        .expect_success()?
        .expect_result("ship", "PASS")?;

    // clap's validation contracts must propagate through the forwarder recipe.
    let conflict = run::just(root, &["test", "--e2e", "--all"])?;
    assert!(!conflict.success, "conflicting scopes must fail");
    assert!(conflict.stderr.contains("cannot be used with"));
    let invalid = run::just(root, &["test", "--scope", "bogus"])?;
    assert!(!invalid.success, "an unknown scope must fail");
    assert!(invalid.stderr.contains("invalid value"));

    // The documented "replace the stub body" step: `up` now serves the app.
    host.wire_up_to_app()?;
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
