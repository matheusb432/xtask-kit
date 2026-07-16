//! Development setup.

use anyhow::Result;

use crate::{
    process::{self, Status},
    verb::Verb,
};

pub(crate) fn run() -> Result<()> {
    // Replace with project setup.
    process::run("noop", "true", &[])?;
    process::result(Verb::BOOTSTRAP, Status::Pass);
    Ok(())
}
