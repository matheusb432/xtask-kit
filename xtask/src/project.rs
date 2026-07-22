//! Project policy.

use crate::verbs::test::{CargoTestProfile, Scope, TestProfile};

pub(crate) const TEST: TestProfile = TestProfile {
    scope_default: Scope::Unit,
    runner_cargo: Some(CargoTestProfile {
        label_unit: "xtask",
        package_e2e: "xtask-kit-e2e",
    }),
};
