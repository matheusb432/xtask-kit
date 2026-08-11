//! Project policy.

use anyhow::Result;
use xtk_test::{Test, TestCountDiscovery, surface};

use crate::{task::Step, verbs::up::Profile};

const APP_PACKAGE: &str = "xtk-web-example";

pub(crate) fn tests() -> Result<Vec<Test>> {
    Ok(vec![
        Test::try_new("xtask", surface::CARGO, "cargo")?
            .args(["test", "-p", "xtask"])
            .test_count_discovery(TestCountDiscovery::CARGO_TEST_HARNESS)
            .verbose_arguments(["--", "--nocapture"]),
        Test::try_new("web", surface::CARGO, "cargo")?
            .args(["test", "-p", APP_PACKAGE])
            .test_count_discovery(TestCountDiscovery::CARGO_TEST_HARNESS)
            .verbose_arguments(["--", "--nocapture"]),
    ])
}

pub(crate) fn up_step(profile: Profile) -> Step {
    let release_argument = match profile {
        Profile::Debug => None,
        Profile::Release => Some("--release"),
    };
    Step::new("up", "cargo", ["run", "-p", APP_PACKAGE]).with_arguments(release_argument)
}
