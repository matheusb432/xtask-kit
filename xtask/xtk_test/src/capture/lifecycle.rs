use std::{
    fmt::Write as FmtWrite,
    io,
    process::ExitStatus,
    thread,
    time::{Duration, Instant},
};

use command_group::GroupChild;

use super::{
    CaptureSink,
    spool::{OutputSnapshot, OutputSpools},
};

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
        if let Err(error) = spools.drain_snapshot(sink) {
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
    let group_id = child.id();
    let mut errors = CleanupErrors {
        termination: terminate_group(child).err(),
        reaping: None,
        group: None,
        output: None,
    };
    let mut leader_reaped = matches!(&end, LifecycleEnd::Exited(_));
    let Some(deadline) = Instant::now().checked_add(CLEANUP_GRACE) else {
        errors.reaping = Some("test cleanup grace exceeds the supported clock range".into());
        let _ = drain_snapshot(spools, sink, &mut errors);
        return end_with_cleanup_errors(end, errors);
    };
    let mut previous_snapshot = drain_snapshot(spools, sink, &mut errors);

    for cleanup_attempt in 0..poll_count_max(CLEANUP_GRACE, CLEANUP_POLL_INTERVAL) {
        poll_leader(child, &mut leader_reaped, &mut errors);
        let snapshot = drain_snapshot(spools, sink, &mut errors);
        let observed_group = group_state(group_id, &mut errors);
        let output_is_stable = snapshots_are_stable(previous_snapshot, snapshot);

        if cleanup_attempt > 0 && leader_reaped && observed_group.gone && output_is_stable {
            let final_snapshot = drain_snapshot(spools, sink, &mut errors);
            let final_group_state = group_state(group_id, &mut errors);
            if final_group_state.gone && snapshots_are_stable(snapshot, final_snapshot) {
                return end_with_cleanup_errors(end, errors);
            }
            previous_snapshot = final_snapshot.or(snapshot);
        } else {
            previous_snapshot = snapshot;
        }

        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        thread::sleep(remaining.min(CLEANUP_POLL_INTERVAL));
    }

    let final_snapshot = drain_snapshot(spools, sink, &mut errors);
    let final_group_state = group_state(group_id, &mut errors);
    if !leader_reaped {
        errors.reaping.get_or_insert_with(|| {
            format!(
                "test process did not exit during the {} ms cleanup grace",
                CLEANUP_GRACE.as_millis()
            )
        });
    }
    if final_group_state.present {
        errors.group.get_or_insert_with(|| {
            format!(
                "test process group was still present after the {} ms cleanup grace",
                CLEANUP_GRACE.as_millis()
            )
        });
    }
    if !snapshots_are_stable(previous_snapshot, final_snapshot) {
        errors.output.get_or_insert_with(|| {
            format!(
                "test output changed during the {} ms cleanup grace",
                CLEANUP_GRACE.as_millis()
            )
        });
    }

    end_with_cleanup_errors(end, errors)
}

fn poll_leader(child: &mut GroupChild, leader_reaped: &mut bool, errors: &mut CleanupErrors) {
    match child.try_wait() {
        Ok(Some(_)) => *leader_reaped = true,
        Ok(None) => {}
        Err(error) => {
            errors.reaping.get_or_insert_with(|| {
                format!("failed to reap test process group during cleanup: {error}")
            });
        }
    }
}

fn drain_snapshot(
    spools: &mut OutputSpools,
    sink: &mut CaptureSink,
    errors: &mut CleanupErrors,
) -> Option<OutputSnapshot> {
    match spools.drain_snapshot(sink) {
        Ok(snapshot) => Some(snapshot),
        Err(error) => {
            errors.output.get_or_insert_with(|| {
                format!("failed to drain test output spools during cleanup: {error}")
            });
            None
        }
    }
}

fn group_state(group_id: u32, errors: &mut CleanupErrors) -> GroupState {
    match inspect_group(group_id) {
        Ok(state) => state,
        Err(error) => {
            errors.group.get_or_insert(error);
            GroupState {
                gone: false,
                present: false,
            }
        }
    }
}

#[cfg(unix)]
fn inspect_group(group_id: u32) -> Result<GroupState, String> {
    let group_id = libc::pid_t::try_from(group_id)
        .map_err(|_| format!("test process group id {group_id} is outside the supported range"))?;
    if group_id <= 0 {
        return Err(format!("test process group id {group_id} is invalid"));
    }

    if unsafe { libc::kill(-group_id, 0) } == 0 {
        return Ok(GroupState {
            gone: false,
            present: true,
        });
    }

    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::ESRCH) {
        Ok(GroupState {
            gone: true,
            present: false,
        })
    } else {
        Err(format!("failed to inspect test process group: {error}"))
    }
}

#[cfg(not(unix))]
fn inspect_group(_group_id: u32) -> Result<GroupState, String> {
    Ok(GroupState {
        gone: false,
        present: false,
    })
}

fn snapshots_are_stable(previous: Option<OutputSnapshot>, current: Option<OutputSnapshot>) -> bool {
    matches!((previous, current), (Some(previous), Some(current)) if previous == current)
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

struct GroupState {
    gone: bool,
    present: bool,
}

struct CleanupErrors {
    termination: Option<String>,
    reaping: Option<String>,
    group: Option<String>,
    output: Option<String>,
}

impl CleanupErrors {
    fn message(self) -> Option<String> {
        let mut message = self.termination;
        append_error(&mut message, self.reaping);
        append_error(&mut message, self.group);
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
