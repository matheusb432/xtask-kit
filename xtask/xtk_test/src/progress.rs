use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::Path,
    time::{Duration, Instant},
};

use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};

use crate::{
    Error, Run,
    output::{SharedWriter, TerminalDimensions, WriterTerminal},
    report::Status,
};

const HISTORY_LIMIT: usize = 5;
const HISTORY_READ_BYTES_MAX: usize = 4 * 1024;
const PROGRESS_BAR_WIDTH_MAX: usize = 24;
const PROGRESS_BAR_DELIMITER_WIDTH: usize = 2;

pub(super) struct RunProgress {
    display_scope: String,
    total: usize,
    estimate: Option<Duration>,
    started: Instant,
    rendered: Option<usize>,
    terminal: bool,
    dimensions: TerminalDimensions,
    stderr: SharedWriter,
    active: Option<ProgressBar>,
}

impl RunProgress {
    pub(super) fn start(
        run: &Run,
        stderr: SharedWriter,
        stderr_terminal: bool,
        dimensions: impl Into<TerminalDimensions>,
    ) -> Result<Self, Error> {
        let labels = run
            .tests
            .iter()
            .map(|test| test.label.clone())
            .collect::<Vec<_>>();
        let display_scope = display_scope(&run.scope, &labels);
        let estimate = History::load_best_effort(&history_path(run)).estimate();
        let dimensions = dimensions.into();
        let active = if stderr_terminal && !run.verbose {
            let bar = ProgressBar::with_draw_target(
                estimate.map(duration_ms),
                ProgressDrawTarget::term_like(Box::new(WriterTerminal::with_dimensions(
                    stderr.clone(),
                    dimensions.clone(),
                ))),
            );
            Some(bar)
        } else {
            None
        };

        let mut progress = Self {
            display_scope,
            total: run.tests.len(),
            estimate,
            started: Instant::now(),
            rendered: None,
            terminal: stderr_terminal,
            dimensions,
            stderr,
            active,
        };
        progress.update(0)?;
        Ok(progress)
    }

    pub(super) fn update(&mut self, completed: usize) -> Result<(), Error> {
        let remaining = self.remaining();
        if let Some(bar) = &self.active {
            let message = active_line(&self.display_scope, completed, self.total, remaining, true);
            bar.set_style(progress_style(progress_bar_width(
                &message,
                self.dimensions.width(),
            )));
            bar.set_message(message);
            if let Some(estimate) = self.estimate {
                bar.set_position(duration_ms(self.started.elapsed()).min(duration_ms(estimate)));
            }
            bar.tick();
        } else if self.rendered != Some(completed) {
            self.rendered = Some(completed);
            write_progress_line(
                &self.stderr,
                &active_line(
                    &self.display_scope,
                    completed,
                    self.total,
                    remaining,
                    self.terminal,
                ),
            )?;
        }
        self.output_result()
    }

    pub(super) fn finish(mut self, status: Status) -> Result<(), Error> {
        if let Some(bar) = &self.active {
            bar.finish_and_clear();
            self.output_result()?;
        }
        self.active = None;
        write_progress_line(
            &self.stderr,
            &complete_line(&self.display_scope, self.total, status, self.terminal),
        )?;
        self.output_result()?;
        Ok(())
    }

    fn remaining(&self) -> Option<Duration> {
        self.estimate
            .map(|estimate| estimate.saturating_sub(self.started.elapsed()))
    }

    fn output_result(&self) -> Result<(), Error> {
        self.stderr.error().map_or(Ok(()), |error| {
            self.hide_active();
            Err(Error::io("render", "stderr", error))
        })
    }

    fn hide_active(&self) {
        if let Some(bar) = &self.active {
            bar.set_draw_target(ProgressDrawTarget::hidden());
        }
    }
}

impl Drop for RunProgress {
    fn drop(&mut self) {
        if self.stderr.error().is_some() {
            self.hide_active();
        }
        if let Some(bar) = self.active.take() {
            bar.finish_and_clear();
        }
    }
}

fn duration_ms(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn write_progress_line(stderr: &SharedWriter, line: &str) -> Result<(), Error> {
    stderr
        .write_all(format!("{line}\n").as_bytes())
        .map_err(|error| Error::io("write", "stderr", error))
}

pub(super) fn record_success(run: &Run, elapsed: Duration) {
    let path = history_path(run);
    let mut history = History::load_best_effort(&path);
    history.record(elapsed);
    history.save_best_effort(&path);
}

fn history_path(run: &Run) -> std::path::PathBuf {
    run.artifacts_path
        .join("timings/tests")
        .join(format!("{}.txt", run.scope))
}

pub(super) fn display_scope(scope: &str, labels: &[String]) -> String {
    if labels.len() == 1 {
        scope.to_string()
    } else {
        format!("{scope}[{}]", labels.join(","))
    }
}

pub(super) fn active_line(
    scope: &str,
    completed: usize,
    total: usize,
    remaining: Option<Duration>,
    color: bool,
) -> String {
    let state = remaining.map_or_else(
        || "estimating...".to_string(),
        |remaining| format!("~{}", format_remaining(remaining)),
    );
    paint(&format!("{scope} {completed}/{total} {state}"), "37", color)
}

pub(super) fn complete_line(scope: &str, total: usize, status: Status, color: bool) -> String {
    let (word, code) = match status {
        Status::Pass => ("pass", "32"),
        Status::Fail => ("fail", "31"),
    };
    paint(&format!("{scope} {total}/{total} {word}"), code, color)
}

fn progress_bar_width(message: &str, terminal_width: u16) -> usize {
    let width = usize::from(terminal_width)
        .saturating_sub(console::measure_text_width(message).saturating_add(1))
        .min(PROGRESS_BAR_WIDTH_MAX);
    if width > PROGRESS_BAR_DELIMITER_WIDTH {
        width
    } else {
        0
    }
}

fn progress_style(bar_width: usize) -> ProgressStyle {
    let template = if bar_width == 0 {
        "{msg:.white}".to_string()
    } else {
        let open = '{';
        let close = '}';
        let inner_width = bar_width - PROGRESS_BAR_DELIMITER_WIDTH;
        format!(
            "\x1b[38;2;242;133;0m[{open}bar:{inner_width}.#F28500/#F28500{close}]\x1b[0m {open}msg:.white{close}"
        )
    };
    ProgressStyle::with_template(&template)
        .expect("progress template is valid")
        .progress_chars("=> ")
}

fn format_remaining(remaining: Duration) -> String {
    let seconds = remaining
        .as_secs()
        .saturating_add(u64::from(remaining.subsec_nanos() > 0));
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn paint(line: &str, code: &str, color: bool) -> String {
    if color {
        format!("\x1b[{code}m{line}\x1b[0m")
    } else {
        line.to_string()
    }
}

#[derive(Default)]
pub(super) struct History {
    samples: VecDeque<u64>,
}

impl History {
    pub(super) fn load_best_effort(path: &Path) -> Self {
        let Ok(mut file) = File::open(path) else {
            return Self::default();
        };
        let Ok(file_length) = file.metadata().map(|metadata| metadata.len()) else {
            return Self::default();
        };
        let read_length = file_length.min(HISTORY_READ_BYTES_MAX as u64);
        let read_start = file_length.saturating_sub(read_length);
        let leading_partial = if read_start == 0 {
            false
        } else {
            let mut byte = [0];
            if file
                .seek(SeekFrom::Start(read_start - 1))
                .and_then(|_| file.read_exact(&mut byte))
                .is_err()
            {
                return Self::default();
            }
            byte[0] != b'\n'
        };
        if file.seek(SeekFrom::Start(read_start)).is_err() {
            return Self::default();
        }

        let mut tail = Vec::with_capacity(usize::try_from(read_length).unwrap_or_default());
        if file.take(read_length).read_to_end(&mut tail).is_err() {
            return Self::default();
        }

        Self::parse_tail(&tail, leading_partial)
    }

    pub(super) fn parse(text: &str) -> Self {
        let mut history = Self::default();
        for sample in text.lines().filter_map(|line| line.parse().ok()) {
            history.record_ms(sample);
        }
        history
    }

    pub(super) fn estimate(&self) -> Option<Duration> {
        let mut samples = self.samples.iter().copied().collect::<Vec<_>>();
        samples.sort_unstable();
        let middle = samples.len() / 2;
        let estimate = match samples.len() % 2 {
            0 if middle > 0 => {
                let lower = samples[middle - 1];
                let upper = samples[middle];
                Some(lower + (upper - lower) / 2)
            }
            _ => samples.get(middle).copied(),
        };
        estimate.map(Duration::from_millis)
    }

    pub(super) fn record(&mut self, elapsed: Duration) {
        let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        self.record_ms(elapsed_ms);
    }

    pub(super) fn save_best_effort(&self, path: &Path) {
        let Some(parent) = path.parent() else {
            return;
        };
        if fs::create_dir_all(parent).is_err() {
            return;
        }
        let samples = self
            .samples
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        let _ = fs::write(path, format!("{samples}\n"));
    }

    fn record_ms(&mut self, sample: u64) {
        if self.samples.len() == HISTORY_LIMIT {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    fn parse_tail(tail: &[u8], leading_partial: bool) -> Self {
        let tail = if leading_partial {
            let Some(line_end) = tail.iter().position(|byte| *byte == b'\n') else {
                return Self::default();
            };
            &tail[line_end + 1..]
        } else {
            tail
        };
        let Ok(text) = std::str::from_utf8(tail) else {
            return Self::default();
        };
        Self::parse(text)
    }

    #[cfg(test)]
    fn samples(&self) -> Vec<u64> {
        self.samples.iter().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        io::{self, Write},
        sync::{
            Arc,
            atomic::{AtomicBool, AtomicUsize, Ordering},
        },
        time::Duration,
    };

    use tempfile::TempDir;

    use super::{
        HISTORY_READ_BYTES_MAX, History, RunProgress, active_line, complete_line, display_scope,
    };
    use crate::{Run, Test, output, output::SharedWriter, report::Status};

    #[test]
    fn renders_plain_progress_words() {
        let labels = ["unit".to_string(), "web".to_string(), "e2e".to_string()];
        let all = display_scope("all", &labels);
        let e2e = display_scope("e2e", &["e2e".to_string()]);

        assert_eq!(
            active_line(&all, 0, 3, None, false),
            "all[unit,web,e2e] 0/3 estimating..."
        );
        assert_eq!(
            active_line(&all, 1, 3, Some(Duration::from_secs(8)), false),
            "all[unit,web,e2e] 1/3 ~00:08"
        );
        assert_eq!(
            complete_line(&all, 3, Status::Pass, false),
            "all[unit,web,e2e] 3/3 pass"
        );
        assert_eq!(
            active_line(&e2e, 0, 1, None, false),
            "e2e 0/1 estimating..."
        );
        assert_eq!(complete_line(&e2e, 1, Status::Fail, false), "e2e 1/1 fail");
    }

    #[test]
    fn keeps_the_latest_five_successful_timing_samples() {
        let history = History::parse("1000\n7000\n3000\ninvalid\n5000\n9000\n11000\n");

        assert_eq!(history.samples(), [7000, 3000, 5000, 9000, 11000]);
        assert_eq!(history.estimate(), Some(Duration::from_secs(7)));
    }

    #[test]
    fn loads_the_latest_five_samples_from_a_bounded_valid_tail() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("history.txt");
        let mut file = vec![b'\xff'; HISTORY_READ_BYTES_MAX + 1];
        file.extend_from_slice(b"\n100\n200\n300\n400\n500\n600\n700\n");
        fs::write(&path, file).unwrap();

        let history = History::load_best_effort(&path);

        assert_eq!(history.samples(), [300, 400, 500, 600, 700]);
    }

    #[test]
    fn computes_the_standard_even_sample_median() {
        let two = History::parse("1000\n3000\n");
        let four = History::parse("1000\n3000\n5000\n7000\n");

        assert_eq!(two.estimate(), Some(Duration::from_secs(2)));
        assert_eq!(four.estimate(), Some(Duration::from_secs(4)));
    }

    #[test]
    fn renders_interactive_progress_through_the_injected_terminal() {
        let temp = TempDir::new().unwrap();
        let (stderr, bytes) = output::shared_buffer();
        let mut estimating = RunProgress::start(&run(), stderr.clone(), true, 80).unwrap();
        estimating.update(0).unwrap();
        estimating.finish(Status::Pass).unwrap();
        let run = run_with_estimate(&temp);
        let mut pass = RunProgress::start(&run, stderr.clone(), true, 80).unwrap();
        pass.started = pass
            .started
            .checked_sub(Duration::from_millis(500))
            .unwrap();
        pass.update(0).unwrap();
        pass.finish(Status::Pass).unwrap();
        let mut fail = RunProgress::start(&run, stderr, true, 80).unwrap();
        fail.update(0).unwrap();
        fail.finish(Status::Fail).unwrap();

        let output = String::from_utf8(output::read_buffer(&bytes)).unwrap();
        assert!(output.contains("\x1b[37m"), "{output:?}");
        assert!(output.contains("\x1b[38;2;242;133;0m[="));
        assert!(output.contains("\x1b[32mall[unit,web,e2e] 3/3 pass\x1b[0m"));
        assert!(output.contains("\x1b[31mall[unit,web,e2e] 3/3 fail\x1b[0m"));
        assert!(output.contains("all[unit,web,e2e] 0/3 estimating..."));
    }

    #[test]
    fn renders_verbose_terminal_progress_in_white() {
        let (stderr, bytes) = output::shared_buffer();
        let run = run().verbose(true);
        let mut progress = RunProgress::start(&run, stderr, true, 80).unwrap();
        progress.update(1).unwrap();
        progress.finish(Status::Pass).unwrap();

        let output = String::from_utf8(output::read_buffer(&bytes)).unwrap();
        assert!(
            output.contains("\x1b[37mall[unit,web,e2e] 1/3 estimating...\x1b[0m"),
            "{output:?}"
        );
    }

    #[test]
    fn collapses_the_interactive_bar_before_truncating_the_message() {
        let (stderr, bytes) = output::shared_buffer();
        let message = "all[unit,web,e2e] 0/3 estimating...";
        let width = u16::try_from(message.len()).unwrap();
        let mut progress = RunProgress::start(&run(), stderr, true, width).unwrap();
        progress.update(0).unwrap();
        progress.finish(Status::Pass).unwrap();

        let output = String::from_utf8(output::read_buffer(&bytes)).unwrap();
        let visible = without_ansi(&output);
        assert!(visible.contains(message));
        assert!(rendered_bar(&visible, message).is_empty());
    }

    #[test]
    fn delimits_the_24_column_interactive_bar() {
        let (stderr, bytes) = output::shared_buffer();
        let message = "all[unit,web,e2e] 0/3 estimating...";
        let _progress = RunProgress::start(&run(), stderr, true, 120).unwrap();

        let output = String::from_utf8(output::read_buffer(&bytes)).unwrap();
        let visible = without_ansi(&output);
        let bar = rendered_bar(&visible, message);
        assert_eq!(bar.chars().count(), 24);
        assert!(bar.starts_with('['));
        assert!(bar.ends_with(']'));
    }

    #[test]
    fn renders_only_complete_delimited_bars_at_the_width_boundary() {
        let message = "all[unit,web,e2e] 0/3 estimating...";
        let message_width = u16::try_from(message.len()).unwrap();

        for (available_width, expected_bar) in [(2, ""), (3, "[ ]")] {
            let (stderr, bytes) = output::shared_buffer();
            let terminal_width = message_width + 1 + available_width;
            let _progress = RunProgress::start(&run(), stderr, true, terminal_width).unwrap();
            let output = String::from_utf8(output::read_buffer(&bytes)).unwrap();
            let visible = without_ansi(&output);

            assert_eq!(rendered_bar(&visible, message), expected_bar);
        }
    }

    #[test]
    fn first_interactive_draw_does_not_move_above_its_origin() {
        let (stderr, bytes) = output::shared_buffer();
        stderr.write_all(b"sentinel\n").unwrap();
        let _progress = RunProgress::start(&run(), stderr, true, 80).unwrap();

        let output = String::from_utf8(output::read_buffer(&bytes)).unwrap();
        let draw = output.strip_prefix("sentinel\n").unwrap();
        assert!(!draw.contains("\x1b[0A"));
    }

    #[test]
    fn reports_a_writer_error_from_a_dynamic_progress_update() {
        let (stderr, writes_fail, _) = switch_writer();
        let mut progress = RunProgress::start(&run(), stderr, true, 80).unwrap();
        writes_fail.store(true, Ordering::Relaxed);

        assert!(progress.update(1).is_err());
    }

    #[test]
    fn finishing_and_dropping_after_a_render_error_do_not_write_again() {
        let (stderr, writes_fail, calls) = counting_switch_writer();
        let mut progress = RunProgress::start(&run(), stderr, true, 80).unwrap();
        writes_fail.store(true, Ordering::Relaxed);

        assert!(progress.update(1).is_err());
        assert!(progress.active.as_ref().unwrap().is_hidden());
        let calls_after_error = calls.load(Ordering::SeqCst);

        assert!(progress.finish(Status::Pass).is_err());
        assert_eq!(calls.load(Ordering::SeqCst), calls_after_error);
    }

    #[test]
    fn reports_a_flush_error_while_clearing_the_final_progress_bar() {
        let (stderr, _, flushes_fail) = switch_writer();
        let progress = RunProgress::start(&run(), stderr, true, 80).unwrap();
        flushes_fail.store(true, Ordering::Relaxed);

        assert!(progress.finish(Status::Pass).is_err());
    }

    fn run() -> Run {
        Run::new(
            "all",
            [
                Test::new("unit", "test"),
                Test::new("web", "test"),
                Test::new("e2e", "test"),
            ],
        )
    }

    fn run_with_estimate(temp: &TempDir) -> Run {
        let timing_path = temp.path().join("timings/tests/all.txt");
        fs::create_dir_all(timing_path.parent().unwrap()).unwrap();
        fs::write(timing_path, "1000\n").unwrap();
        run().artifacts_path(temp.path())
    }

    fn switch_writer() -> (SharedWriter, Arc<AtomicBool>, Arc<AtomicBool>) {
        let writes_fail = Arc::new(AtomicBool::new(false));
        let flushes_fail = Arc::new(AtomicBool::new(false));
        let writer = SwitchWriter {
            writes_fail: Arc::clone(&writes_fail),
            flushes_fail: Arc::clone(&flushes_fail),
        };
        (SharedWriter::new(writer), writes_fail, flushes_fail)
    }

    fn counting_switch_writer() -> (SharedWriter, Arc<AtomicBool>, Arc<AtomicUsize>) {
        let writes_fail = Arc::new(AtomicBool::new(false));
        let calls = Arc::new(AtomicUsize::new(0));
        let writer = CountingSwitchWriter {
            writes_fail: Arc::clone(&writes_fail),
            calls: Arc::clone(&calls),
        };
        (SharedWriter::new(writer), writes_fail, calls)
    }

    struct SwitchWriter {
        writes_fail: Arc<AtomicBool>,
        flushes_fail: Arc<AtomicBool>,
    }

    impl Write for SwitchWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.writes_fail.load(Ordering::Relaxed) {
                Err(io::Error::other("dynamic write failure"))
            } else {
                Ok(bytes.len())
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            if self.flushes_fail.load(Ordering::Relaxed) {
                Err(io::Error::other("finish flush failure"))
            } else {
                Ok(())
            }
        }
    }

    struct CountingSwitchWriter {
        writes_fail: Arc<AtomicBool>,
        calls: Arc<AtomicUsize>,
    }

    impl Write for CountingSwitchWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.writes_fail.load(Ordering::Relaxed) {
                Err(io::Error::other("dynamic write failure"))
            } else {
                Ok(bytes.len())
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.writes_fail.load(Ordering::Relaxed) {
                Err(io::Error::other("dynamic flush failure"))
            } else {
                Ok(())
            }
        }
    }

    fn without_ansi(output: &str) -> String {
        let mut visible = String::new();
        let mut characters = output.chars();
        while let Some(character) = characters.next() {
            if character != '\x1b' {
                visible.push(character);
                continue;
            }
            if characters.next() != Some('[') {
                continue;
            }
            for character in characters.by_ref() {
                if character.is_ascii_alphabetic() {
                    break;
                }
            }
        }
        visible
    }

    fn rendered_bar<'output>(output: &'output str, message: &str) -> &'output str {
        let message_start = output.find(message).unwrap();
        let prefix = output[..message_start].rsplit(['\r', '\n']).next().unwrap();
        if prefix.is_empty() {
            return prefix;
        }
        prefix
            .strip_suffix(' ')
            .expect("rendered bar is separated from its message")
    }
}
