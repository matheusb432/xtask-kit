use std::{
    collections::VecDeque,
    fs,
    io::Write,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Sender},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};

use crate::{Error, Run, report::Status};

const HISTORY_LIMIT: usize = 5;
const PROGRESS_TEMPLATE: &str = "{wide_bar:.#F28500/#F28500} {msg:.white}";
const TICK_INTERVAL: Duration = Duration::from_millis(250);

pub(super) struct RunProgress {
    display_scope: String,
    total: usize,
    estimate: Option<Duration>,
    history: History,
    history_path: std::path::PathBuf,
    started: Instant,
    completed: Arc<AtomicUsize>,
    rendered: usize,
    terminal: bool,
    active: Option<ActiveProgress>,
}

struct ActiveProgress {
    bar: ProgressBar,
    stop: Sender<()>,
    ticker: Option<JoinHandle<()>>,
}

impl RunProgress {
    pub(super) fn start(
        run: &Run,
        stderr: &mut dyn Write,
        stderr_terminal: bool,
    ) -> Result<Self, Error> {
        let labels = run
            .tests
            .iter()
            .map(|test| test.label.clone())
            .collect::<Vec<_>>();
        let display_scope = display_scope(&run.scope, &labels);
        let history_path = run
            .artifacts_path
            .join("timings/tests")
            .join(format!("{}.txt", run.scope));
        let history = History::load(&history_path);
        let estimate = history.estimate();
        let completed = Arc::new(AtomicUsize::new(0));
        let terminal = stderr_terminal && !run.verbose;
        let active = if terminal {
            Some(ActiveProgress::start(
                display_scope.clone(),
                run.tests.len(),
                estimate,
                Arc::clone(&completed),
            ))
        } else {
            write_progress_line(
                stderr,
                &active_line(&display_scope, 0, run.tests.len(), estimate, false),
            )?;
            None
        };

        Ok(Self {
            display_scope,
            total: run.tests.len(),
            estimate,
            history,
            history_path,
            started: Instant::now(),
            completed,
            rendered: 0,
            terminal: stderr_terminal,
            active,
        })
    }

    pub(super) fn update(&mut self, completed: usize, stderr: &mut dyn Write) -> Result<(), Error> {
        self.completed.store(completed, Ordering::Relaxed);
        if self.active.is_none() && completed != self.rendered {
            self.rendered = completed;
            write_progress_line(
                stderr,
                &active_line(
                    &self.display_scope,
                    completed,
                    self.total,
                    self.remaining(),
                    false,
                ),
            )?;
        }
        Ok(())
    }

    pub(super) fn finish(mut self, status: Status, stderr: &mut dyn Write) -> Result<(), Error> {
        self.stop();
        write_progress_line(
            stderr,
            &complete_line(&self.display_scope, self.total, status, self.terminal),
        )?;
        if status == Status::Pass {
            self.history.record(self.started.elapsed());
            self.history.save(&self.history_path);
        }
        Ok(())
    }

    fn remaining(&self) -> Option<Duration> {
        self.estimate
            .map(|estimate| estimate.saturating_sub(self.started.elapsed()))
    }

    fn stop(&mut self) {
        if let Some(mut active) = self.active.take() {
            active.stop();
        }
    }
}

impl Drop for RunProgress {
    fn drop(&mut self) {
        self.stop();
    }
}

impl ActiveProgress {
    fn start(
        scope: String,
        total: usize,
        estimate: Option<Duration>,
        completed: Arc<AtomicUsize>,
    ) -> Self {
        let bar = ProgressBar::with_draw_target(
            estimate.map(duration_ms),
            ProgressDrawTarget::stderr_with_hz(4),
        );
        bar.set_style(
            ProgressStyle::with_template(progress_template())
                .expect("progress template is valid")
                .progress_chars("=> "),
        );

        let (stop, receiver) = mpsc::channel();
        let ticker_bar = bar.clone();
        let ticker = std::thread::spawn(move || {
            let started = Instant::now();
            loop {
                let elapsed = started.elapsed();
                let remaining = estimate.map(|estimate| estimate.saturating_sub(elapsed));
                if let Some(estimate) = estimate {
                    ticker_bar.set_position(duration_ms(elapsed).min(duration_ms(estimate)));
                } else {
                    ticker_bar.tick();
                }
                ticker_bar.set_message(active_line(
                    &scope,
                    completed.load(Ordering::Relaxed),
                    total,
                    remaining,
                    false,
                ));
                match receiver.recv_timeout(TICK_INTERVAL) {
                    Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
        });

        Self {
            bar,
            stop,
            ticker: Some(ticker),
        }
    }

    fn stop(&mut self) {
        let _ = self.stop.send(());
        if let Some(ticker) = self.ticker.take() {
            let _ = ticker.join();
        }
        self.bar.finish_and_clear();
    }
}

fn duration_ms(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn write_progress_line(stderr: &mut dyn Write, line: &str) -> Result<(), Error> {
    writeln!(stderr, "{line}").map_err(|error| Error::io("write", "stderr", error))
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

pub(super) const fn progress_template() -> &'static str {
    PROGRESS_TEMPLATE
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
    pub(super) fn load(path: &Path) -> Self {
        fs::read_to_string(path).map_or_else(|_| Self::default(), |text| Self::parse(&text))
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
        samples
            .get(samples.len() / 2)
            .copied()
            .map(Duration::from_millis)
    }

    pub(super) fn record(&mut self, elapsed: Duration) {
        let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        self.record_ms(elapsed_ms);
    }

    pub(super) fn save(&self, path: &Path) {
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

    #[cfg(test)]
    fn samples(&self) -> Vec<u64> {
        self.samples.iter().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{History, active_line, complete_line, display_scope, progress_template};
    use crate::report::Status;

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
    fn renders_forced_color_and_plain_progress_styles() {
        let active = active_line("e2e", 0, 1, None, true);
        let pass = complete_line("e2e", 1, Status::Pass, true);
        let fail = complete_line("e2e", 1, Status::Fail, true);
        let plain = active_line("e2e", 0, 1, None, false);

        assert!(active.contains("\x1b[37m"));
        assert!(progress_template().contains("wide_bar"));
        assert!(progress_template().contains("#F28500"));
        assert!(pass.contains("\x1b[32m"));
        assert!(fail.contains("\x1b[31m"));
        assert!(!plain.contains('\x1b'));
    }
}
