//! Lint verb and Clippy plans.

use anyhow::Result;

use crate::{
    process::{self, Status},
    task::{self, Step},
    verb::Verb,
};

pub(crate) fn run() -> Result<()> {
    task::check_all(&[check_step()], "run `just fix`")?;
    process::result(Verb::LINT, Status::Pass);
    Ok(())
}

pub(super) fn check_step() -> Step {
    Step::new(
        "clippy",
        "cargo",
        [
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )
}

pub(super) fn fix_step(arguments_extra: &[String]) -> Step {
    Step::new(
        "clippy:fix",
        "cargo",
        [
            "clippy",
            "--fix",
            "--workspace",
            "--all-targets",
            "--allow-dirty",
        ],
    )
    .with_arguments(arguments_extra.iter().cloned())
}
