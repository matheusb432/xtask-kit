//! Project policy.

use crate::verbs::test::{Scope, TestProfile};

pub(crate) const TEST: TestProfile = TestProfile {
    scope_default: Scope::Unit,
    runner_cargo: None,
};
