//! Project policy.

use anyhow::Result;
use xtk_test::{Test, summary};

pub(crate) fn tests() -> Result<Vec<Test>> {
    Ok(vec![
        Test::try_new("xtask", "cargo")?
            .args(["test", "-p", "xtask"])
            .verbose_arguments(["--", "--nocapture"])
            .summary_parser(summary::cargo),
        Test::try_new("web", "just")?
            .args(["web", "test"])
            .verbose_arguments(["--", "--nocapture"])
            .summary_parser(summary::cargo),
    ])
}
