//! Project policy.

use xtk_test::Test;

use crate::verbs::test::Scope;

pub(crate) const TEST_SCOPE_DEFAULT: Scope = Scope::Unit;

pub(crate) fn tests_unit() -> Vec<Test> {
    vec![Test::new("unit", "cargo").arg("--version")]
}

pub(crate) fn tests_e2e() -> Vec<Test> {
    vec![
        Test::new("e2e", "cargo")
            .arg("--version")
            .accepts_evidences(),
    ]
}
