//! Rust formatting and lint plans.

use super::FormatMode;
use crate::task::Step;

/// Plans workspace rustfmt; nightly writes use two passes.
pub(super) fn format_steps(toolchain: Option<&str>, mode: FormatMode) -> Vec<Step> {
    let passes = match (toolchain, mode) {
        (Some(_), FormatMode::Write) => 2,
        _ => 1,
    };
    (0..passes)
        .map(|_| {
            Step::new(
                "rustfmt",
                "cargo",
                toolchain.map(|toolchain| format!("+{toolchain}")),
            )
            .with_arguments(["fmt", "--all"])
            .with_arguments(mode.check_argument())
        })
        .collect()
}

/// Plans rustfmt for sources outside the workspace.
pub(super) fn source_format_steps(
    toolchain: Option<&str>,
    files: &[String],
    mode: FormatMode,
) -> Vec<Step> {
    if files.is_empty() {
        return Vec::new();
    }
    let passes = match (toolchain, mode) {
        (Some(_), FormatMode::Write) => 2,
        _ => 1,
    };
    (0..passes)
        .map(|_| {
            let step = match toolchain {
                Some(toolchain) => {
                    Step::new("rustfmt:template", "rustup", ["run", toolchain, "rustfmt"])
                }
                None => Step::new("rustfmt:template", "rustfmt", Vec::<&str>::new()),
            };
            step.with_arguments(mode.check_argument())
                .with_arguments(files.iter().cloned())
        })
        .collect()
}

pub(super) fn clippy_check_step() -> Step {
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

pub(super) fn clippy_fix_step(arguments_extra: &[String]) -> Step {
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

    fn arguments_of(step: &Step) -> Vec<&str> {
        step.arguments().iter().map(String::as_str).collect()
    }

    #[test]
    fn stable_fmt_is_a_single_plain_pass() {
        let write = format_steps(None, FormatMode::Write);
        assert_eq!(write.len(), 1);
        assert_eq!(arguments_of(&write[0]), ["fmt", "--all"]);

        let check = format_steps(None, FormatMode::Check);
        assert_eq!(check.len(), 1);
        assert_eq!(arguments_of(&check[0]), ["fmt", "--all", "--check"]);
    }

    #[test]
    fn pinned_nightly_prefixes_the_toolchain() {
        let steps = format_steps(Some("nightly-x"), FormatMode::Check);
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].program(), "cargo");
        assert_eq!(
            arguments_of(&steps[0]),
            ["+nightly-x", "fmt", "--all", "--check"]
        );
    }

    #[test]
    fn nightly_write_double_passes_without_check() {
        let steps = format_steps(Some("nightly-x"), FormatMode::Write);
        assert_eq!(steps.len(), 2);
        assert!(
            steps
                .iter()
                .all(|step| !arguments_of(step).contains(&"--check"))
        );
    }

    #[test]
    fn excluded_sources_use_the_pinned_rustfmt() {
        let files = vec!["template/src/main.rs".to_string()];
        let steps = source_format_steps(Some("nightly-x"), &files, FormatMode::Check);
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].program(), "rustup");
        assert_eq!(
            arguments_of(&steps[0]),
            [
                "run",
                "nightly-x",
                "rustfmt",
                "--check",
                "template/src/main.rs"
            ]
        );
    }

    #[test]
    fn clippy_steps_target_the_whole_workspace() {
        let check_step = clippy_check_step();
        assert_eq!(
            arguments_of(&check_step),
            [
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings"
            ]
        );

        let fix = clippy_fix_step(&["-W".into(), "clippy::nursery".into()]);
        assert_eq!(
            arguments_of(&fix),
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
