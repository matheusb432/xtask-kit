//! Markdown formatting plans.

use super::FormatMode;
use crate::task::Step;

const PLUGINS: &[&str] = &[
    "mdformat-gfm",
    "mdformat-gfm-alerts",
    "mdformat-wikilink",
    "mdformat-frontmatter",
];

pub(super) fn format_step(files: &[String], mode: FormatMode) -> Option<Step> {
    if files.is_empty() {
        return None;
    }
    Some(
        Step::new("mdformat", "uvx", ["--python", "3.13"])
            .with_arguments(PLUGINS.iter().flat_map(|plugin| ["--with", *plugin]))
            .with_arguments(["mdformat"])
            .with_arguments(mode.check_argument())
            .with_arguments(files.iter().cloned()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argument_values(step: &Step) -> Vec<&str> {
        step.arguments().iter().map(String::as_str).collect()
    }

    #[test]
    fn markdown_arguments_match_mode() {
        let files = vec!["a.md".to_string(), "docs/b.md".to_string()];
        let write = format_step(&files, FormatMode::Write).unwrap();
        assert_eq!(write.program(), "uvx");
        assert_eq!(
            argument_values(&write),
            [
                "--python",
                "3.13",
                "--with",
                "mdformat-gfm",
                "--with",
                "mdformat-gfm-alerts",
                "--with",
                "mdformat-wikilink",
                "--with",
                "mdformat-frontmatter",
                "mdformat",
                "a.md",
                "docs/b.md",
            ]
        );

        let check = format_step(&files, FormatMode::Check).unwrap();
        assert_eq!(
            argument_values(&check),
            [
                "--python",
                "3.13",
                "--with",
                "mdformat-gfm",
                "--with",
                "mdformat-gfm-alerts",
                "--with",
                "mdformat-wikilink",
                "--with",
                "mdformat-frontmatter",
                "mdformat",
                "--check",
                "a.md",
                "docs/b.md",
            ]
        );
    }

    #[test]
    fn markdown_step_is_none_without_files() {
        assert!(format_step(&[], FormatMode::Write).is_none());
    }
}
