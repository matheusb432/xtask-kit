//! Project policy.

use anyhow::Result;
use xtk_test::{Test, surface};

pub(crate) fn tests() -> Result<Vec<Test>> {
    Ok(vec![
        Test::try_new("unit", surface::OPAQUE, "cargo")?.arg("--version"),
    ])
}
