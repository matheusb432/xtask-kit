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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clippy_check_denies_warnings_for_every_target() {
        let step = check_step();

        assert_eq!(step.program(), "cargo");
        assert_eq!(
            step.arguments(),
            [
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings"
            ]
        );
    }

    #[test]
    fn clippy_fix_includes_forwarded_arguments() {
        let step = fix_step(&["-W".into(), "clippy::nursery".into()]);

        assert_eq!(
            step.arguments(),
            [
                "clippy",
                "--fix",
                "--workspace",
                "--all-targets",
                "--allow-dirty",
                "-W",
                "clippy::nursery"
            ]
        );
    }
}
