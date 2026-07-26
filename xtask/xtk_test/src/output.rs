use std::{
    fmt,
    io::{self, Write},
    sync::{Arc, Mutex, MutexGuard},
};

use indicatif::TermLike;

#[derive(Clone)]
pub(super) struct SharedWriter {
    state: Arc<Mutex<WriterState>>,
}

struct WriterState {
    writer: Box<dyn Write + Send>,
    error: Option<LatchedError>,
}

#[derive(Clone)]
struct LatchedError {
    kind: io::ErrorKind,
    message: String,
}

impl LatchedError {
    fn from_io(error: &io::Error) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }

    fn writer_lock_poisoned() -> Self {
        Self {
            kind: io::ErrorKind::Other,
            message: "output writer lock poisoned".to_string(),
        }
    }

    fn to_io_error(&self) -> io::Error {
        io::Error::new(self.kind, self.message.clone())
    }
}

impl SharedWriter {
    pub(super) fn new(writer: impl Write + Send + 'static) -> Self {
        Self {
            state: Arc::new(Mutex::new(WriterState {
                writer: Box::new(writer),
                error: None,
            })),
        }
    }

    pub(super) fn write_all(&self, bytes: &[u8]) -> io::Result<()> {
        let mut state = self.lock_state();
        let result = match &state.error {
            Some(error) => return Err(error.to_io_error()),
            None => state.writer.write_all(bytes),
        };
        Self::latch_result(&mut state, result)
    }

    pub(super) fn flush(&self) -> io::Result<()> {
        let mut state = self.lock_state();
        let result = match &state.error {
            Some(error) => return Err(error.to_io_error()),
            None => state.writer.flush(),
        };
        Self::latch_result(&mut state, result)
    }

    pub(super) fn error(&self) -> Option<io::Error> {
        self.lock_state()
            .error
            .as_ref()
            .map(LatchedError::to_io_error)
    }

    fn lock_state(&self) -> MutexGuard<'_, WriterState> {
        match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => {
                let mut state = poisoned.into_inner();
                state
                    .error
                    .get_or_insert_with(LatchedError::writer_lock_poisoned);
                state
            }
        }
    }

    fn latch_result(state: &mut WriterState, result: io::Result<()>) -> io::Result<()> {
        match result {
            Ok(()) => Ok(()),
            Err(error) => {
                let error = state
                    .error
                    .get_or_insert_with(|| LatchedError::from_io(&error));
                Err(error.to_io_error())
            }
        }
    }
}

// Keeps progress rendering bounded when terminal dimensions are unavailable.
const TERMINAL_SIZE_FALLBACK: (u16, u16) = (24, 80);

#[derive(Clone)]
pub(super) enum TerminalDimensions {
    Fixed { width: u16, height: u16 },
    LiveStderr(console::Term),
}

impl TerminalDimensions {
    pub(super) fn fixed(width: u16) -> Self {
        Self::Fixed { width, height: 20 }
    }

    pub(super) fn live_stderr() -> Self {
        Self::LiveStderr(console::Term::stderr())
    }

    fn size(&self) -> (u16, u16) {
        match self {
            Self::Fixed { width, height } => (*height, *width),
            Self::LiveStderr(terminal) => terminal.size_checked().unwrap_or(TERMINAL_SIZE_FALLBACK),
        }
    }

    pub(super) fn width(&self) -> u16 {
        self.size().1
    }
}

impl From<u16> for TerminalDimensions {
    fn from(width: u16) -> Self {
        Self::fixed(width)
    }
}

#[derive(Clone)]
pub(super) struct WriterTerminal {
    writer: SharedWriter,
    dimensions: TerminalDimensions,
}

impl WriterTerminal {
    #[cfg(test)]
    pub(super) fn new(writer: SharedWriter, width: u16) -> Self {
        Self::with_dimensions(writer, TerminalDimensions::fixed(width))
    }

    pub(super) fn with_dimensions(writer: SharedWriter, dimensions: TerminalDimensions) -> Self {
        Self { writer, dimensions }
    }

    fn write_control(&self, control: impl AsRef<[u8]>) -> io::Result<()> {
        self.writer.write_all(control.as_ref())
    }
}

impl fmt::Debug for WriterTerminal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WriterTerminal")
            .field("size", &self.dimensions.size())
            .finish_non_exhaustive()
    }
}

impl TermLike for WriterTerminal {
    fn width(&self) -> u16 {
        self.dimensions.size().1
    }

    fn height(&self) -> u16 {
        self.dimensions.size().0
    }

    fn move_cursor_up(&self, lines: usize) -> io::Result<()> {
        if lines == 0 {
            Ok(())
        } else {
            self.write_control(format!("\x1b[{lines}A"))
        }
    }

    fn move_cursor_down(&self, lines: usize) -> io::Result<()> {
        if lines == 0 {
            Ok(())
        } else {
            self.write_control(format!("\x1b[{lines}B"))
        }
    }

    fn move_cursor_right(&self, columns: usize) -> io::Result<()> {
        if columns == 0 {
            Ok(())
        } else {
            self.write_control(format!("\x1b[{columns}C"))
        }
    }

    fn move_cursor_left(&self, columns: usize) -> io::Result<()> {
        if columns == 0 {
            Ok(())
        } else {
            self.write_control(format!("\x1b[{columns}D"))
        }
    }

    fn write_line(&self, line: &str) -> io::Result<()> {
        self.writer.write_all(format!("{line}\n").as_bytes())
    }

    fn write_str(&self, text: &str) -> io::Result<()> {
        self.writer.write_all(text.as_bytes())
    }

    fn clear_line(&self) -> io::Result<()> {
        self.write_control("\r\x1b[2K")
    }

    fn flush(&self) -> io::Result<()> {
        self.writer.flush()
    }
}

#[cfg(test)]
pub(super) fn shared_buffer() -> (SharedWriter, Arc<Mutex<Vec<u8>>>) {
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let writer = BufferWriter {
        bytes: Arc::clone(&bytes),
    };
    (SharedWriter::new(writer), bytes)
}

#[cfg(test)]
pub(super) fn read_buffer(bytes: &Arc<Mutex<Vec<u8>>>) -> Vec<u8> {
    bytes
        .lock()
        .map_or_else(|_| Vec::new(), |bytes| bytes.clone())
}

#[cfg(test)]
struct BufferWriter {
    bytes: Arc<Mutex<Vec<u8>>>,
}

#[cfg(test)]
impl Write for BufferWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes
            .lock()
            .map_err(|_| io::Error::other("output buffer lock poisoned"))?
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{self, Write},
        sync::{
            Arc, Barrier,
            atomic::{AtomicUsize, Ordering},
        },
        thread,
    };

    use indicatif::TermLike;

    use super::{SharedWriter, WriterTerminal, read_buffer, shared_buffer};

    #[test]
    fn zero_distance_cursor_moves_are_noops() {
        let (writer, bytes) = shared_buffer();
        let terminal = WriterTerminal::new(writer, 80);

        terminal.move_cursor_up(0).unwrap();
        terminal.move_cursor_down(0).unwrap();
        terminal.move_cursor_left(0).unwrap();
        terminal.move_cursor_right(0).unwrap();

        assert!(read_buffer(&bytes).is_empty());
    }

    #[test]
    fn concurrent_writes_retain_the_first_failure() {
        const WORKER_COUNT: usize = 8;

        let calls = Arc::new(AtomicUsize::new(0));
        let writer = SharedWriter::new(FirstAndLaterFailureWriter {
            calls: Arc::clone(&calls),
        });
        let start = Arc::new(Barrier::new(WORKER_COUNT + 1));
        let workers = (0..WORKER_COUNT)
            .map(|_| {
                let start = Arc::clone(&start);
                let writer = writer.clone();
                thread::spawn(move || {
                    start.wait();
                    writer.write_all(b"output").unwrap_err().to_string()
                })
            })
            .collect::<Vec<_>>();

        start.wait();
        let errors = workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .collect::<Vec<_>>();

        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(errors.iter().all(|error| error == "first write failure"));
        assert_eq!(writer.error().unwrap().to_string(), "first write failure");
        assert_eq!(writer.error().unwrap().to_string(), "first write failure");
    }

    #[test]
    fn writer_failures_remain_available_after_the_adapter_returns() {
        let writer = SharedWriter::new(FailingWriter::writes());

        assert!(writer.write_all(b"output").is_err());
        assert!(
            writer
                .error()
                .unwrap()
                .to_string()
                .contains("write failure")
        );
    }

    #[test]
    fn flush_failures_remain_available_after_the_adapter_returns() {
        let writer = SharedWriter::new(FailingWriter::flushes());

        assert!(writer.flush().is_err());
        assert!(
            writer
                .error()
                .unwrap()
                .to_string()
                .contains("flush failure")
        );
    }

    #[test]
    fn poisoned_writer_failures_remain_available_after_the_adapter_returns() {
        let writer = SharedWriter::new(Vec::new());
        let lock = Arc::clone(&writer.state);
        let _ = thread::spawn(move || {
            let _guard = lock.lock().unwrap();
            panic!("poison writer lock");
        })
        .join();

        assert!(writer.write_all(b"output").is_err());
        assert!(
            writer
                .error()
                .unwrap()
                .to_string()
                .contains("writer lock poisoned")
        );
    }

    struct FailingWriter {
        writes: bool,
    }

    impl FailingWriter {
        fn writes() -> Self {
            Self { writes: true }
        }

        fn flushes() -> Self {
            Self { writes: false }
        }
    }

    impl Write for FailingWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.writes {
                Err(io::Error::other("write failure"))
            } else {
                Ok(bytes.len())
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            if self.writes {
                Ok(())
            } else {
                Err(io::Error::other("flush failure"))
            }
        }
    }

    struct FirstAndLaterFailureWriter {
        calls: Arc<AtomicUsize>,
    }

    impl Write for FirstAndLaterFailureWriter {
        fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
            if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
                Err(io::Error::other("first write failure"))
            } else {
                Err(io::Error::other("later write failure"))
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}
