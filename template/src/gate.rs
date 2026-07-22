//! Captured gate runs: full output to a log file, a summary table on stdout,
//! and the extended `RESULT scope=… status=… <label>=… … log=…` contract line.

mod capture;
mod counts;
mod render;

use std::{
    fmt::Write as _,
    io::{IsTerminal, Write as _},
    path::{Path, PathBuf},
    time::Instant,
};

use anyhow::{Context, Result, bail};
pub(crate) use counts::Kind;

use crate::{task::Step, verb::Verb};

/// Lines of a failing step's output echoed to stderr in non-verbose mode.
const FAILURE_TAIL_LINES: usize = 80;

/// A step paired with the count parser for its output.
pub(crate) struct Job {
    step: Step,
    kind: Kind,
}

impl Job {
    pub(crate) fn new(step: Step, kind: Kind) -> Self {
        Self { step, kind }
    }
}

/// Runs jobs with captured output: the full log lands in
/// `<target>/xtask/logs/<scope>.log`, stdout gets the summary table and the
/// `RESULT` line, and a failing job's tail is surfaced on stderr.
pub(crate) fn run(scope: Verb, jobs: &[Job], verbose: bool) -> Result<()> {
    let log = log_path(scope);
    if let Some(parent) = log.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }

    let wall = Instant::now();
    let mut log_content = String::new();
    let mut outcomes = Vec::with_capacity(jobs.len());
    let mut failures = Vec::new();
    for job in jobs {
        let execution = capture::run_step(&job.step, verbose)?;
        let _ = writeln!(log_content, "=== step: {} ===", job.step.label());
        log_content.push_str(&execution.output);
        if !execution.passed {
            failures.push((job.step.label().to_string(), execution.output.clone()));
        }
        outcomes.push(render::Outcome {
            label: job.step.label().to_string(),
            passed: execution.passed,
            summary: counts::summarize(job.kind, &execution.output),
            elapsed: execution.elapsed,
        });
    }
    let wall = wall.elapsed();

    std::fs::write(&log, &log_content).with_context(|| format!("writing {}", log.display()))?;

    let color = std::io::stdout().is_terminal();
    print!(
        "{}",
        render::summary_table(scope.as_str(), &outcomes, wall, color)
    );
    if !verbose {
        surface_failures(&failures);
    }
    println!(
        "{}",
        render::result_line(scope.as_str(), &outcomes, &log.display().to_string())
    );

    if failures.is_empty() {
        Ok(())
    } else {
        bail!("{scope} failed (full output: {})", log.display());
    }
}

/// Echoes the tail of each failing job to stderr; verbose mode already
/// streamed everything live.
fn surface_failures(failures: &[(String, String)]) {
    let mut stderr = std::io::stderr().lock();
    for (label, output) in failures {
        writeln!(stderr, "--- {label} failed (tail) ---").ok();
        let lines: Vec<&str> = output.lines().collect();
        let start = lines.len().saturating_sub(FAILURE_TAIL_LINES);
        for line in &lines[start..] {
            writeln!(stderr, "{line}").ok();
        }
    }
}

fn log_path(scope: Verb) -> PathBuf {
    let target =
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
    log_path_in(&target, scope)
}

fn log_path_in(target_directory: &Path, scope: Verb) -> PathBuf {
    target_directory
        .join("xtask")
        .join("logs")
        .join(format!("{scope}.log"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_path_lives_under_the_target_directory() {
        assert_eq!(
            log_path_in(Path::new("target"), Verb::TEST),
            Path::new("target")
                .join("xtask")
                .join("logs")
                .join("test.log")
        );
    }
}
