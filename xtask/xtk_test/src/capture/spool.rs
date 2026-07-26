use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek},
    path::{Path, PathBuf},
    process::{self, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

use super::CaptureSink;

const READ_BUFFER_BYTES: usize = 8 * 1024;
const SPOOL_CREATE_ATTEMPTS_MAX: usize = 16;

static SPOOL_ID_NEXT: AtomicU64 = AtomicU64::new(0);

pub(super) struct OutputSpools {
    stdout: SpoolReader,
    stderr: SpoolReader,
}

impl OutputSpools {
    pub(super) fn new(log_path: &Path) -> io::Result<Self> {
        let (stdout, stderr) = create_spool_pair(
            |stream| SpoolReader::create(log_path, stream),
            |stdout| fs::remove_file(stdout.into_path()),
        )?;

        Ok(Self { stdout, stderr })
    }

    pub(super) fn child_stdio(&self) -> io::Result<(Stdio, Stdio)> {
        let stdout = OpenOptions::new().append(true).open(&self.stdout.path)?;
        let stderr = OpenOptions::new().append(true).open(&self.stderr.path)?;
        Ok((Stdio::from(stdout), Stdio::from(stderr)))
    }

    pub(super) fn drain_snapshot(&mut self, sink: &mut CaptureSink) -> io::Result<OutputSnapshot> {
        Ok(OutputSnapshot {
            stdout_length: self.stdout.drain_snapshot(sink)?,
            stderr_length: self.stderr.drain_snapshot(sink)?,
        })
    }

    pub(super) fn remove(self) -> Result<(), String> {
        let stdout_path = self.stdout.into_path();
        let stderr_path = self.stderr.into_path();
        let stdout_error = remove_spool(&stdout_path).err();
        let stderr_error = remove_spool(&stderr_path).err();

        match (stdout_error, stderr_error) {
            (None, None) => Ok(()),
            (Some(error), None) | (None, Some(error)) => Err(error),
            (Some(stdout), Some(stderr)) => Err(format!("{stdout}; {stderr}")),
        }
    }
}

fn create_spool_pair<T>(
    mut create: impl FnMut(&str) -> io::Result<T>,
    rollback_stdout: impl FnOnce(T) -> io::Result<()>,
) -> io::Result<(T, T)> {
    let stdout = create("stdout")?;
    let stderr = match create("stderr") {
        Ok(stderr) => stderr,
        Err(error) => return Err(with_stdout_rollback_context(error, rollback_stdout(stdout))),
    };
    Ok((stdout, stderr))
}

fn with_stdout_rollback_context(error: io::Error, rollback: io::Result<()>) -> io::Error {
    match rollback {
        Ok(()) => error,
        Err(rollback_error) => io::Error::new(
            error.kind(),
            format!("{error}; failed to remove stdout test output spool: {rollback_error}"),
        ),
    }
}

struct SpoolReader {
    path: PathBuf,
    file: File,
}

impl SpoolReader {
    fn create(log_path: &Path, stream: &str) -> io::Result<Self> {
        let parent = log_path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "test log path has no parent")
        })?;
        let file_name = log_path.file_name().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "test log path has no file name",
            )
        })?;

        for _ in 0..SPOOL_CREATE_ATTEMPTS_MAX {
            let path = spool_path(parent, file_name, stream);
            match OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(file) => return Ok(Self { path, file }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }

        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not create a unique test output spool",
        ))
    }

    fn drain_snapshot(&mut self, sink: &mut CaptureSink) -> io::Result<u64> {
        let reader_offset = self.file.stream_position()?;
        let spool_length = self.file.metadata()?.len();
        let remaining = spool_length.checked_sub(reader_offset).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "test output spool became shorter than its reader offset",
            )
        })?;
        let mut buffer = [0; READ_BUFFER_BYTES];
        let buffer_length = u64::try_from(buffer.len()).expect("buffer length fits u64");
        let read_count = remaining.div_ceil(buffer_length);
        let mut remaining = remaining;
        for _ in 0..read_count {
            let chunk_length = remaining.min(buffer_length);
            let chunk_length = usize::try_from(chunk_length).expect("chunk length fits usize");
            self.file.read_exact(&mut buffer[..chunk_length])?;
            sink.write_chunk(&buffer[..chunk_length])?;
            remaining -= u64::try_from(chunk_length).expect("chunk length fits u64");
        }
        Ok(spool_length)
    }

    fn into_path(self) -> PathBuf {
        let Self { path, file } = self;
        drop(file);
        path
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct OutputSnapshot {
    stdout_length: u64,
    stderr_length: u64,
}

fn spool_path(parent: &Path, file_name: &std::ffi::OsStr, stream: &str) -> PathBuf {
    let mut spool_name = OsString::from(file_name);
    let id = SPOOL_ID_NEXT.fetch_add(1, Ordering::Relaxed);
    spool_name.push(format!(".{stream}.xtk-{}-{id}", process::id()));
    parent.join(spool_name)
}

fn remove_spool(path: &Path) -> Result<(), String> {
    fs::remove_file(path).map_err(|error| {
        format!(
            "failed to remove test output spool `{}`: {error}",
            path.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::create_spool_pair;

    #[test]
    fn preserves_stderr_creation_error_when_stdout_rollback_fails() {
        let error = create_spool_pair(
            |stream| match stream {
                "stdout" => Ok(()),
                "stderr" => Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "stderr spool creation failed",
                )),
                _ => unreachable!(),
            },
            |()| Err(io::Error::other("stdout spool rollback failed")),
        )
        .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(
            error.to_string(),
            "stderr spool creation failed; failed to remove stdout test output spool: stdout spool rollback failed"
        );
    }
}
