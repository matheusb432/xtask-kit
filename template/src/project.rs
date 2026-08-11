//! Project policy.

use anyhow::Result;
use xtk_test::{Test, surface};

use crate::{task::Step, verbs::up::Profile};

pub(crate) fn tests() -> Result<Vec<Test>> {
    Ok(vec![
        Test::try_new("unit", surface::OPAQUE, "cargo")?.arg("--version"),
    ])
}

pub(crate) fn up_step(_profile: Profile) -> Step {
    // Replace with the app command.
    Step::new("up", "true", Vec::<String>::new())
}
