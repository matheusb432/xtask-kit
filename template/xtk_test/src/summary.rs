//! Parses Cargo and Vitest summary lines.

/// Summarizes Cargo test result lines.
pub fn cargo(output: &str) -> Option<String> {
    let mut lines = output
        .lines()
        .filter(|line| line.trim_start().starts_with("test result:"));
    let (mut passed, mut failed) = cargo_counts(lines.next()?)?;

    for line in lines {
        let (line_passed, line_failed) = cargo_counts(line)?;
        passed += line_passed;
        failed += line_failed;
    }

    Some(format_counts(passed, failed))
}

/// Summarizes Vitest aggregate output.
pub fn vitest(output: &str) -> Option<String> {
    let line = output
        .lines()
        .map(str::trim_start)
        .find(|line| line.starts_with("Tests"))?;
    let passed = count_for(line, "passed");
    let failed = count_for(line, "failed");
    if passed.is_none() && failed.is_none() {
        return None;
    }

    Some(format_counts(
        passed.unwrap_or_default(),
        failed.unwrap_or_default(),
    ))
}

fn cargo_counts(line: &str) -> Option<(usize, usize)> {
    Some((count_for(line, "passed")?, count_for(line, "failed")?))
}

fn count_for(line: &str, label: &str) -> Option<usize> {
    let words = line.split_whitespace().collect::<Vec<_>>();
    let position = words
        .iter()
        .position(|word| word.trim_matches(';') == label)?;
    words.get(position.checked_sub(1)?)?.parse().ok()
}

fn format_counts(passed: usize, failed: usize) -> String {
    if failed == 0 {
        return format!("{passed} pass");
    }

    format!("{passed} pass, {failed} fail")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_accumulates_every_result_line() {
        assert_eq!(
            cargo(
                "test result: ok. 12 passed; 0 failed;\n\
                 test result: FAILED. 3 passed; 2 failed;\n"
            ),
            Some("15 pass, 2 fail".to_string())
        );
    }

    #[test]
    fn vitest_reads_counts_in_either_order() {
        assert_eq!(
            vitest(" Tests  2 failed | 274 passed (276)\n"),
            Some("274 pass, 2 fail".to_string())
        );
        assert_eq!(
            vitest(" Tests  274 passed (276) | 2 failed\n"),
            Some("274 pass, 2 fail".to_string())
        );
    }

    #[test]
    fn vitest_all_failed_uses_zero_passes() {
        assert_eq!(
            vitest(" Tests  2 failed (2)\n"),
            Some("0 pass, 2 fail".to_string())
        );
    }

    #[test]
    fn summaries_reject_unrecognized_output() {
        assert_eq!(cargo("test complete"), None);
        assert_eq!(vitest("Tests complete"), None);
    }
}
