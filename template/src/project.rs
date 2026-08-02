//! Project policy.

use xtk_test::Test;

use crate::verbs::test::Scope;

pub(crate) const TEST_SCOPE_DEFAULT: Scope = Scope::Unit;

pub(crate) fn tests_unit() -> Vec<Test> {
    vec![
        Test::try_new("unit", "cargo")
            .expect("unit test definition is valid")
            .arg("--version"),
    ]
}

pub(crate) fn tests_e2e() -> Vec<Test> {
    vec![
        Test::try_new("e2e", "cargo")
            .expect("E2E test definition is valid")
            .arg("--version")
            .accepts_evidences(),
    ]
}
