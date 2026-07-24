//! Aggregate static check verb.

use anyhow::Result;

use super::{ast_grep, format, lint};
use crate::{
    process::{self, Status},
    task::{self, Step},
    verb::Verb,
};

pub(crate) fn run() -> Result<()> {
    task::check_all(
        &steps(format::check_steps()?, ast_grep::check_step()),
        "run `just fix` / `just fmt`",
    )?;
    process::result(Verb::CHECK, Status::Pass);
    Ok(())
}

fn steps(mut formatting: Vec<Step>, ast_grep: Option<Step>) -> Vec<Step> {
    formatting.push(lint::check_step());
    formatting.extend(ast_grep);
    formatting
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::Step;

    #[test]
    fn aggregate_steps_append_lint_then_ast_grep() {
        let formatting = vec![
            Step::new("rustfmt", "rustfmt", Vec::<&str>::new()),
            Step::new("rumdl", "rumdl", Vec::<&str>::new()),
        ];

        let steps = steps(
            formatting,
            Some(Step::new("check-ast-grep-rules", "ast-grep", ["scan"])),
        );
        let labels = steps.iter().map(Step::label).collect::<Vec<_>>();

        assert_eq!(
            labels,
            ["rustfmt", "rumdl", "clippy", "check-ast-grep-rules"]
        );
    }

    #[test]
    fn ast_grep_step_omitted_without_config() {
        let steps = steps(
            vec![Step::new("rustfmt", "rustfmt", Vec::<&str>::new())],
            None,
        );
        let labels = steps.iter().map(Step::label).collect::<Vec<_>>();

        assert_eq!(labels, ["rustfmt", "clippy"]);
    }
}
