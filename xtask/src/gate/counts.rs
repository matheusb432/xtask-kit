//! Best-effort test-count parsing for captured step output.
//!
//! A wording the parser cannot read degrades to `None` (blank summary column)
//! rather than failing the run. The exact runner phrasings are pinned by the
//! tests below so an output change is caught locally.

use std::fmt::Write as _;

/// Output format of a step's runner; selects the count parser.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    /// `cargo test` output (`test result: ok. N passed; …` lines).
    Cargo,
    /// No parseable counts; the summary column stays blank.
    Plain,
}

/// Parses a one-line count summary (e.g. `84 passed`) from `output`, or `None`
/// when the runner emits nothing parseable.
pub(super) fn summarize(kind: Kind, output: &str) -> Option<String> {
    match kind {
        Kind::Cargo => cargo_counts(output),
        Kind::Plain => None,
    }
}

/// Aggregates `test result: ok. N passed; M failed; …` lines across test
/// binaries into a single `<P> passed[, <F> failed]` summary.
fn cargo_counts(output: &str) -> Option<String> {
    let mut passed = 0u64;
    let mut failed = 0u64;
    let mut seen = false;
    for line in output.lines() {
        let line = line.trim();
        if !line.starts_with("test result:") {
            continue;
        }
        seen = true;
        passed += count_before(line, "passed").unwrap_or(0);
        failed += count_before(line, "failed").unwrap_or(0);
    }
    seen.then(|| format_counts(passed, failed))
}

fn format_counts(passed: u64, failed: u64) -> String {
    let mut counts = format!("{passed} passed");
    if failed > 0 {
        let _ = write!(counts, ", {failed} failed");
    }
    counts
}

/// Finds the integer token immediately preceding the word `keyword` on a line,
/// tolerating trailing punctuation on the keyword token (e.g. `passed;`).
fn count_before(line: &str, keyword: &str) -> Option<u64> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    for (index, token) in tokens.iter().enumerate() {
        let clean = token.trim_end_matches([';', '.', ',']);
        if clean == keyword
            && index > 0
            && let Ok(count) = tokens[index - 1].parse::<u64>()
        {
            return Some(count);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_counts_aggregate_across_test_binaries() {
        let output = "\
running 12 tests
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 72 tests
test result: ok. 72 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.44s
";
        assert_eq!(summarize(Kind::Cargo, output).as_deref(), Some("84 passed"));
    }

    #[test]
    fn cargo_counts_surface_failures() {
        let output =
            "test result: FAILED. 80 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out\n";
        assert_eq!(
            summarize(Kind::Cargo, output).as_deref(),
            Some("80 passed, 4 failed")
        );
    }

    #[test]
    fn unparseable_output_degrades_to_none() {
        assert_eq!(summarize(Kind::Cargo, "no counts here\n"), None);
    }

    #[test]
    fn plain_kind_never_parses() {
        assert_eq!(summarize(Kind::Plain, "test result: ok. 3 passed;\n"), None);
    }
}
