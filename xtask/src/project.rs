//! Project policy.

use anyhow::Result;
use xtk_test::{Test, surface};

pub(crate) fn tests() -> Result<Vec<Test>> {
    Ok(vec![
        Test::try_new("xtask", surface::CARGO, "cargo")?
            .args(["test", "-p", "xtask"])
            .verbose_arguments(["--", "--nocapture"]),
        Test::try_new("web", surface::CARGO, "just")?
            .args(["web", "test"])
            .verbose_arguments(["--", "--nocapture"]),
    ])
}
