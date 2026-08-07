//! Aggregate static check verb.

use anyhow::Result;

use super::{ast_grep, format, lint};
use crate::{
    process::{self, Status},
    task,
    verb::Verb,
};

pub(crate) fn run() -> Result<()> {
    let steps = format::check_steps()?
        .into_iter()
        .chain([lint::check_step()])
        .chain(ast_grep::check_step());
    task::check_all(steps, "run `just fix` / `just fmt`")?;
    process::result(Verb::CHECK, Status::Pass);
    Ok(())
}
