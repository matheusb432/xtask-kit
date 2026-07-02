//! Markdown (mdformat) command plan.

use super::FmtMode;
use crate::task::Step;

/// mdformat adapter configuration.
#[derive(Clone, Copy)]
pub(super) struct MarkdownConfig<'config> {
    pub(super) plugins: &'config [&'config str],
    pub(super) files: &'config [String],
}

/// The mdformat step for `mode`, or `None` when there are no Markdown files to format.
///
/// `uvx` provisions the pinned plugin set on demand.
pub(super) fn format_step(config: MarkdownConfig<'_>, mode: FmtMode) -> Option<Step> {
    if config.files.is_empty() {
        return None;
    }
    Some(
        Step::new("mdformat", "uvx", ["--python", "3.13"])
            .args(config.plugins.iter().flat_map(|p| ["--with", *p]))
            .args(["mdformat"])
            .args(mode.check_flag())
            .args(config.files.iter().cloned()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLUGINS: &[&str] = &[
        "mdformat-gfm",
        "mdformat-gfm-alerts",
        "mdformat-wikilink",
        "mdformat-frontmatter",
    ];

    #[test]
    fn markdown_step_carries_plugins_files_and_check_flag() {
        let files = vec!["a.md".to_string(), "docs/b.md".to_string()];
        let write = format_step(
            MarkdownConfig {
                plugins: PLUGINS,
                files: &files,
            },
            FmtMode::Write,
        )
        .unwrap();
        assert_eq!(write.program(), "uvx");
        for plugin in PLUGINS {
            assert!(write.argv().iter().any(|a| a == plugin));
        }
        assert!(!write.argv().iter().any(|a| a == "--check"));
        assert!(write.argv().iter().any(|a| a == "docs/b.md"));
        assert!(
            format_step(
                MarkdownConfig {
                    plugins: PLUGINS,
                    files: &files
                },
                FmtMode::Check
            )
            .unwrap()
            .argv()
            .iter()
            .any(|a| a == "--check")
        );
    }

    #[test]
    fn markdown_step_is_none_without_files() {
        assert!(
            format_step(
                MarkdownConfig {
                    plugins: PLUGINS,
                    files: &[]
                },
                FmtMode::Write
            )
            .is_none()
        );
    }
}
