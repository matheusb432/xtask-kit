//! rumdl command planning for repositories with `.rumdl.toml`.

use super::FormatMode;
use crate::task::Step;

pub(super) fn format_step(files: &[String], mode: FormatMode) -> Option<Step> {
    if files.is_empty() {
        return None;
    }
    Some(
        Step::new("rumdl", "rumdl", ["fmt"])
            .with_arguments(mode.check_argument())
            .with_arguments(files.iter().cloned()),
    )
}

#[cfg(test)]
mod tests {
    use anyhow::Context as _;

    use super::*;

    fn argument_values(step: &Step) -> Vec<&str> {
        step.arguments().iter().map(String::as_str).collect()
    }

    #[test]
    fn markdown_step_carries_files_and_check_flag() -> anyhow::Result<()> {
        let files = vec!["a.md".to_string(), "docs/b.md".to_string()];
        let write = format_step(&files, FormatMode::Write).context("missing write step")?;
        assert_eq!(write.program(), "rumdl");
        assert_eq!(argument_values(&write), ["fmt", "a.md", "docs/b.md",]);

        let check = format_step(&files, FormatMode::Check).context("missing check step")?;
        assert_eq!(
            argument_values(&check),
            ["fmt", "--check", "a.md", "docs/b.md",]
        );
        Ok(())
    }

    #[test]
    fn markdown_step_is_none_without_files() {
        assert!(format_step(&[], FormatMode::Write).is_none());
    }
}
