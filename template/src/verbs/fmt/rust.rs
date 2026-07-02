//! rustfmt and clippy command plans.

use std::path::PathBuf;

use super::FmtMode;
use crate::task::Step;

/// Rust formatting adapter configuration.
#[derive(Clone, Copy)]
pub(super) struct RustfmtConfig<'config> {
    pub(super) toolchain: &'config str,
    pub(super) template_files: &'config [PathBuf],
    pub(super) config_path: &'config str,
}

/// rustfmt steps: the cargo workspace via `--all`, plus excluded template files file-by-file.
///
/// [`FmtMode::Write`] runs each twice so `wrap_comments` converges; [`FmtMode::Check`] is a
/// single `--check` pass. No template step when no template Rust files are present.
pub(super) fn format_steps(config: RustfmtConfig<'_>, mode: FmtMode) -> Vec<Step> {
    let plus = format!("+{}", config.toolchain);
    let passes = match mode {
        FmtMode::Write => 2,
        FmtMode::Check => 1,
    };
    let mut steps = Vec::new();

    for _ in 0..passes {
        steps.push(
            Step::new(
                "rustfmt:workspace",
                "cargo",
                [plus.as_str(), "fmt", "--all"],
            )
            .args(mode.check_flag()),
        );
    }

    if !config.template_files.is_empty() {
        for _ in 0..passes {
            steps.push(
                Step::new(
                    "rustfmt:templates",
                    "rustup",
                    [
                        "run",
                        config.toolchain,
                        "rustfmt",
                        "--edition",
                        "2024",
                        "--config-path",
                        config.config_path,
                    ],
                )
                .args(mode.check_flag())
                .args(
                    config
                        .template_files
                        .iter()
                        .map(|p| p.to_string_lossy().into_owned()),
                ),
            );
        }
    }
    steps
}

/// The clippy *check* step — lints the whole workspace at its configured level.
pub(super) fn clippy_check_step() -> Step {
    Step::new(
        "clippy",
        "cargo",
        ["clippy", "--workspace", "--all-targets"],
    )
}

/// The clippy *fix* step — machine-applicable fixes across the workspace, plus `extra`.
pub(super) fn clippy_fix_step(extra: &[String]) -> Step {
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
    .args(extra.iter().cloned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args_of(step: &Step) -> Vec<&str> {
        step.argv().iter().map(String::as_str).collect()
    }

    fn config(template_files: &[PathBuf]) -> RustfmtConfig<'_> {
        RustfmtConfig {
            toolchain: "nightly-x",
            template_files,
            config_path: "rustfmt.toml",
        }
    }

    #[test]
    fn rustfmt_check_is_single_all_check_pass() {
        let steps = format_steps(config(&[]), FmtMode::Check);
        let ws: Vec<_> = steps
            .iter()
            .filter(|s| s.label() == "rustfmt:workspace")
            .collect();
        assert_eq!(ws.len(), 1);
        let a = args_of(ws[0]);
        assert_eq!(ws[0].program(), "cargo");
        assert!(a.contains(&"+nightly-x") && a.contains(&"--all") && a.contains(&"--check"));
    }

    #[test]
    fn rustfmt_write_double_passes_without_check() {
        let steps = format_steps(config(&[]), FmtMode::Write);
        let ws: Vec<_> = steps
            .iter()
            .filter(|s| s.label() == "rustfmt:workspace")
            .collect();
        assert_eq!(ws.len(), 2);
        assert!(ws.iter().all(|s| !args_of(s).contains(&"--check")));
    }

    #[test]
    fn rustfmt_formats_template_files_when_present() {
        let templates = vec![
            PathBuf::from("templates/a.rs"),
            PathBuf::from("templates/b.rs"),
        ];
        let steps = format_steps(config(&templates), FmtMode::Check);
        let template_step = steps
            .iter()
            .find(|s| s.label() == "rustfmt:templates")
            .unwrap();

        let args = args_of(template_step);
        assert_eq!(template_step.program(), "rustup");
        assert!(args.contains(&"--check"));
        assert!(args.ends_with(&["templates/a.rs", "templates/b.rs"]));
    }

    #[test]
    fn clippy_steps_target_the_whole_workspace() {
        let check_step = clippy_check_step();
        let check = args_of(&check_step);
        assert!(check.contains(&"clippy") && check.contains(&"--workspace"));
        assert!(!check.contains(&"--fix"));

        let fix = clippy_fix_step(&["-W".into(), "clippy::nursery".into()]);
        let a = args_of(&fix);
        assert!(a.contains(&"--fix") && a.contains(&"--allow-dirty"));
        assert!(a.ends_with(&["-W", "clippy::nursery"]));
    }
}
