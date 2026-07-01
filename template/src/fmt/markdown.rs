//! Markdown formatter command-plan adapter.

use super::FmtMode;
use crate::shared::task::{Step, owned};

/// mdformat adapter configuration.
#[derive(Clone, Copy)]
pub(super) struct MarkdownConfig<'config> {
    pub(super) plugins: &'config [&'config str],
    pub(super) files: &'config [String],
}

/// The mdformat step for `mode`, or `None` when there are no Markdown files to format.
///
/// `uvx` provisions the pinned plugin set on demand; files come from `git ls-files` so gitignored
/// paths are never formatted.
pub(super) fn format_step(config: MarkdownConfig<'_>, mode: FmtMode) -> Option<Step> {
    if config.files.is_empty() {
        return None;
    }
    let mut args = owned(&["--python", "3.13"]);
    for plugin in config.plugins {
        args.push("--with".into());
        args.push((*plugin).into());
    }
    args.push("mdformat".into());
    if mode == FmtMode::Check {
        args.push("--check".into());
    }
    for file in config.files {
        args.push(file.clone());
    }
    Some(Step::new("mdformat", "uvx", args))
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
            assert!(write.args().iter().any(|a| a == plugin));
        }
        assert!(!write.args().iter().any(|a| a == "--check"));
        assert!(write.args().iter().any(|a| a == "docs/b.md"));
        assert!(
            format_step(
                MarkdownConfig {
                    plugins: PLUGINS,
                    files: &files
                },
                FmtMode::Check
            )
            .unwrap()
            .args()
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
