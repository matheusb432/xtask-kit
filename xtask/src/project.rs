//! Project policy.

use std::time::Duration;

use xtk_test::{Test, summary};

use crate::verbs::test::Scope;

pub(crate) const TEST_SCOPE_DEFAULT: Scope = Scope::Unit;

pub(crate) fn tests_unit() -> Vec<Test> {
    vec![
        Test::try_new("unit", "cargo")
            .expect("unit test definition is valid")
            .args(["test", "-p", "xtask"])
            .verbose_arguments(["--", "--nocapture"])
            .summary_parser(summary::cargo),
        Test::try_new("web", "just")
            .expect("web test definition is valid")
            .args(["web", "test"])
            .verbose_arguments(["--", "--nocapture"])
            .summary_parser(summary::cargo),
    ]
}

pub(crate) fn tests_e2e() -> Vec<Test> {
    vec![
        Test::try_new("e2e", "cargo")
            .expect("E2E test definition is valid")
            .args(["test", "-p", "xtask-kit-e2e"])
            .verbose_arguments(["--", "--nocapture"])
            .summary_parser(summary::cargo)
            .accepts_evidences()
            .timeout(Duration::from_hours(1)),
    ]
}
