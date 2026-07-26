use std::{fmt::Write as _, path::Path, time::Duration};

use crate::report::{CompletedTest, Status};

pub(super) fn summary_table(scope: &str, tests: &[CompletedTest], color: bool) -> String {
    let label_width = tests
        .iter()
        .map(|test| test.label.len())
        .max()
        .unwrap_or_default();
    let mut table = format!("## {} Summary\n", title_case(scope));
    for test in tests {
        let summary = test.summary.as_deref().unwrap_or_default();
        let _ = writeln!(
            table,
            "{label:<label_width$}  {status}  {summary:<24}  {elapsed:>6}",
            label = test.label,
            status = status_cell(test.status, color),
            elapsed = format_duration(test.elapsed),
        );
    }
    table
}

pub(super) fn footer(artifacts_path: &Path) -> String {
    format!("logs {}/logs/tests\n", artifacts_path.display())
}

pub(super) fn failure_tails(tests: &[CompletedTest]) -> String {
    const FAILURE_TAIL_LINES: usize = 80;

    let mut tails = String::new();
    for test in tests.iter().filter(|test| test.status == Status::Fail) {
        let _ = writeln!(tails, "--- {} failed (tail) ---", test.label);
        let lines = test.captured_output.lines().collect::<Vec<_>>();
        let start = lines.len().saturating_sub(FAILURE_TAIL_LINES);
        for line in &lines[start..] {
            let _ = writeln!(tails, "{line}");
        }
    }
    tails
}

fn title_case(scope: &str) -> String {
    let mut characters = scope.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
        None => String::new(),
    }
}

fn status_cell(status: Status, color: bool) -> String {
    let (word, code) = match status {
        Status::Pass => ("Pass", "32"),
        Status::Fail => ("Fail", "31"),
    };
    if color {
        format!("\x1b[{code}m{word}\x1b[0m")
    } else {
        word.to_string()
    }
}

fn format_duration(elapsed: Duration) -> String {
    format!("{:.1}s", elapsed.as_secs_f64())
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::Duration};

    use super::{failure_tails, footer, summary_table};
    use crate::report::{CompletedTest, Status};

    #[test]
    fn renders_the_human_summary_and_footer_without_a_protocol_line() {
        let tests = [
            completed("unit", Status::Pass, Some("12 pass")),
            completed("web", Status::Pass, None),
            completed("e2e", Status::Fail, Some("1 pass, 1 fail")),
        ];
        let output = format!(
            "{}{}",
            summary_table("all", &tests, false),
            footer(&PathBuf::from(".artifacts"))
        );

        assert!(output.contains("## All Summary\n"));
        assert!(output.contains("unit"));
        assert!(output.contains("web"));
        assert!(output.contains("e2e"));
        assert!(output.contains("logs .artifacts/logs/tests\n"));
        assert!(!output.contains("RESULT"));
        assert!(!output.contains('\x1b'));
    }

    #[test]
    fn renders_persistent_verdicts_with_forced_colors() {
        let pass = [completed("unit", Status::Pass, None)];
        let fail = [completed("e2e", Status::Fail, None)];

        assert!(summary_table("all", &pass, true).contains("\x1b[32mPass\x1b[0m"));
        assert!(summary_table("all", &fail, true).contains("\x1b[31mFail\x1b[0m"));
    }

    #[test]
    fn retains_at_most_eighty_failure_tail_lines() {
        let output = (0..81)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let tests = [CompletedTest {
            label: "e2e".to_string(),
            status: Status::Fail,
            summary: None,
            elapsed: Duration::ZERO,
            log_path: PathBuf::from(".artifacts/logs/tests/e2e.log"),
            captured_output: output,
        }];

        let tails = failure_tails(&tests);

        assert!(tails.contains("--- e2e failed (tail) ---\n"));
        assert!(!tails.contains("line 0\n"));
        assert!(tails.contains("line 1\n"));
        assert_eq!(tails.lines().count(), 81);
    }

    fn completed(label: &str, status: Status, summary: Option<&str>) -> CompletedTest {
        CompletedTest {
            label: label.to_string(),
            status,
            summary: summary.map(str::to_string),
            elapsed: Duration::from_secs(1),
            log_path: PathBuf::from(format!(".artifacts/logs/tests/{label}.log")),
            captured_output: String::new(),
        }
    }
}
