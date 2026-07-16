//! Project policy.

use crate::verbs::test::{CargoTestProfile, Scope, TestProfile};

pub(crate) const TEST: TestProfile = TestProfile {
    scope_default: Scope::All,
    runner_cargo: Some(CargoTestProfile {
        package_e2e: "xtask-kit-e2e",
    }),
};
