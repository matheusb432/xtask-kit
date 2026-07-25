use std::{
    fmt::Write as FmtWrite,
    io,
    process::ExitStatus,
    thread,
    time::{Duration, Instant},
};

use command_group::GroupChild;

use super::{CaptureSink, spool::OutputSpools};

const CHILD_POLL_INTERVAL: Duration = Duration::from_millis(20);
const CLEANUP_GRACE: Duration = Duration::from_millis(250);
const CLEANUP_POLL_INTERVAL: Duration = Duration::from_millis(20);

pub(super) enum WaitResult {
    Exited(ExitStatus),
    TimedOut,
    Failed(String),
}

enum LifecycleEnd {
    Exited(ExitStatus),
    TimedOut,
    Failed(String),
}

pub(super) fn wait_for_lifecycle(
    child: &mut GroupChild,
    spools: &mut OutputSpools,
    sink: &mut CaptureSink,
    timeout: Duration,
) -> WaitResult {
    let started = Instant::now();
    let Some(deadline) = started.checked_add(timeout) else {
        return finish_with_cleanup(
            child,
            spools,
            sink,
            LifecycleEnd::Failed("test timeout exceeds the supported clock range".into()),
        );
    };

    for _ in 0..poll_count_max(timeout, CHILD_POLL_INTERVAL) {
        if let Err(error) = spools.drain(sink) {
            return finish_with_cleanup(
                child,
                spools,
                sink,
                LifecycleEnd::Failed(format!("failed to drain test output spools: {error}")),
            );
        }
        match child.try_wait() {
            Ok(Some(exit_status)) => {
                return finish_with_cleanup(child, spools, sink, LifecycleEnd::Exited(exit_status));
            }
            Ok(None) => {}
            Err(error) => {
                return finish_with_cleanup(
                    child,
                    spools,
                    sink,
                    LifecycleEnd::Failed(format!("failed to poll test process: {error}")),
                );
            }
        }

        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        thread::sleep(remaining.min(CHILD_POLL_INTERVAL));
    }

    finish_with_cleanup(child, spools, sink, LifecycleEnd::TimedOut)
}

fn finish_with_cleanup(
    child: &mut GroupChild,
    spools: &mut OutputSpools,
    sink: &mut CaptureSink,
    end: LifecycleEnd,
) -> WaitResult {
    let mut errors = CleanupErrors {
        termination: terminate_group(child).err(),
        reaping: None,
        output: None,
    };
    let mut exit_status = match &end {
        LifecycleEnd::Exited(status) => Some(*status),
        LifecycleEnd::TimedOut | LifecycleEnd::Failed(_) => None,
    };
    let Some(deadline) = Instant::now().checked_add(CLEANUP_GRACE) else {
        errors.reaping = Some("test cleanup grace exceeds the supported clock range".into());
        return end_with_cleanup_errors(end, errors);
    };
    let mut output_at_eof = false;

    for _ in 0..poll_count_max(CLEANUP_GRACE, CLEANUP_POLL_INTERVAL) {
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_status.get_or_insert(status);
            }
            Ok(None) => {}
            Err(error) => {
                errors.reaping.get_or_insert_with(|| {
                    format!("failed to reap test process group during cleanup: {error}")
                });
            }
        }
        match spools.drain(sink) {
            Ok(at_eof) => output_at_eof = at_eof,
            Err(error) => {
                errors.output.get_or_insert_with(|| {
                    format!("failed to drain test output spools during cleanup: {error}")
                });
            }
        }

        if exit_status.is_some() && output_at_eof {
            break;
        }

        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        thread::sleep(remaining.min(CLEANUP_POLL_INTERVAL));
    }

    if exit_status.is_none() {
        errors.reaping.get_or_insert_with(|| {
            format!(
                "test process did not exit during the {} ms cleanup grace",
                CLEANUP_GRACE.as_millis()
            )
        });
    }
    if !output_at_eof {
        errors.output.get_or_insert_with(|| {
            format!(
                "test output did not reach EOF during the {} ms cleanup grace",
                CLEANUP_GRACE.as_millis()
            )
        });
    }

    end_with_cleanup_errors(end, errors)
}

fn terminate_group(child: &mut GroupChild) -> Result<(), String> {
    match child.kill() {
        Ok(()) => Ok(()),
        Err(error) if group_is_gone(&error) => Ok(()),
        Err(error) => Err(format!("failed to terminate test process group: {error}")),
    }
}

fn group_is_gone(error: &io::Error) -> bool {
    if matches!(
        error.kind(),
        io::ErrorKind::InvalidInput | io::ErrorKind::NotFound
    ) {
        return true;
    }

    #[cfg(unix)]
    {
        error.raw_os_error() == Some(libc::ESRCH)
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn poll_count_max(timeout: Duration, interval: Duration) -> u128 {
    timeout
        .as_nanos()
        .div_ceil(interval.as_nanos())
        .saturating_add(1)
}

fn end_with_cleanup_errors(end: LifecycleEnd, errors: CleanupErrors) -> WaitResult {
    let cleanup_error = errors.message();
    match end {
        LifecycleEnd::Exited(status) => cleanup_error.map_or(WaitResult::Exited(status), |error| {
            WaitResult::Failed(format!("test process cleanup failed after exit: {error}"))
        }),
        LifecycleEnd::TimedOut => cleanup_error.map_or(WaitResult::TimedOut, |error| {
            WaitResult::Failed(format!("test process timed out; {error}"))
        }),
        LifecycleEnd::Failed(reason) => match cleanup_error {
            Some(error) => WaitResult::Failed(format!("{reason}; {error}")),
            None => WaitResult::Failed(reason),
        },
    }
}

struct CleanupErrors {
    termination: Option<String>,
    reaping: Option<String>,
    output: Option<String>,
}

impl CleanupErrors {
    fn message(self) -> Option<String> {
        let mut message = self.termination;
        append_error(&mut message, self.reaping);
        append_error(&mut message, self.output);
        message
    }
}

fn append_error(message: &mut Option<String>, error: Option<String>) {
    let Some(error) = error else {
        return;
    };
    if let Some(message) = message {
        let _ = write!(message, "; {error}");
    } else {
        *message = Some(error);
    }
}
