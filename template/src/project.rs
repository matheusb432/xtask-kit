//! Project policy.

use xtk_test::{Test, surface};

use crate::verbs::test::Scope;

pub(crate) const TEST_SCOPE_DEFAULT: Scope = Scope::Unit;

pub(crate) fn tests_unit() -> Vec<Test> {
    vec![
        Test::try_new("unit", surface::OPAQUE, "cargo")
            .expect("unit test definition is valid")
            .arg("--version"),
    ]
}

pub(crate) fn tests_e2e() -> Vec<Test> {
    vec![
        Test::try_new("e2e", surface::OPAQUE, "cargo")
            .expect("E2E test definition is valid")
            .arg("--version")
            .accepts_evidences(),
    ]
}
