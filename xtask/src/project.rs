//! Project policy.

use std::time::Duration;

use xtk_test::{Test, summary};

use crate::verbs::test::Scope;

pub(crate) const TEST_SCOPE_DEFAULT: Scope = Scope::Unit;

pub(crate) fn tests_unit() -> Vec<Test> {
    vec![
        Test::new("unit", "cargo")
            .args(["test", "-p", "xtask", "-p", "xtk_test"])
            .verbose_arguments(["--", "--nocapture"])
            .summary_parser(summary::cargo),
        Test::new("web", "just")
            .args(["web", "test"])
            .verbose_arguments(["--", "--nocapture"])
            .summary_parser(summary::cargo),
    ]
}

pub(crate) fn tests_e2e() -> Vec<Test> {
    vec![
        Test::new("e2e", "cargo")
            .args(["test", "-p", "xtask-kit-e2e"])
            .verbose_arguments(["--", "--nocapture"])
            .summary_parser(summary::cargo)
            .accepts_evidences()
            .timeout(Duration::from_secs(60 * 60)),
    ]
}
