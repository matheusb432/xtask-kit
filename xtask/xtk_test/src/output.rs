use std::{
    fmt,
    io::{self, Write},
    sync::{Arc, Mutex},
};

use indicatif::TermLike;

#[derive(Clone)]
pub(super) struct SharedWriter {
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    error: Arc<Mutex<Option<String>>>,
}

impl SharedWriter {
    pub(super) fn new(writer: impl Write + Send + 'static) -> Self {
        Self {
            writer: Arc::new(Mutex::new(Box::new(writer))),
            error: Arc::new(Mutex::new(None)),
        }
    }

    pub(super) fn write_all(&self, bytes: &[u8]) -> io::Result<()> {
        let result = {
            match self.writer.lock() {
                Ok(mut writer) => writer.write_all(bytes),
                Err(_) => Err(io::Error::other("output writer lock poisoned")),
            }
        };
        self.record_error(&result);
        result
    }

    pub(super) fn flush(&self) -> io::Result<()> {
        let result = {
            match self.writer.lock() {
                Ok(mut writer) => writer.flush(),
                Err(_) => Err(io::Error::other("output writer lock poisoned")),
            }
        };
        self.record_error(&result);
        result
    }

    pub(super) fn take_error(&self) -> Option<io::Error> {
        self.error.lock().map_or_else(
            |_| Some(io::Error::other("output error state lock poisoned")),
            |mut error| error.take().map(io::Error::other),
        )
    }

    fn record_error(&self, result: &io::Result<()>) {
        let Err(error) = result else {
            return;
        };
        if let Ok(mut recorded) = self.error.lock() {
            recorded.get_or_insert_with(|| error.to_string());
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
        sync::Arc,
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
    fn writer_failures_remain_available_after_the_adapter_returns() {
        let writer = SharedWriter::new(FailingWriter::writes());

        assert!(writer.write_all(b"output").is_err());
        assert!(
            writer
                .take_error()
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
                .take_error()
                .unwrap()
                .to_string()
                .contains("flush failure")
        );
    }

    #[test]
    fn poisoned_writer_failures_remain_available_after_the_adapter_returns() {
        let writer = SharedWriter::new(Vec::new());
        let lock = Arc::clone(&writer.writer);
        let _ = thread::spawn(move || {
            let _guard = lock.lock().unwrap();
            panic!("poison writer lock");
        })
        .join();

        assert!(writer.write_all(b"output").is_err());
        assert!(
            writer
                .take_error()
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
}
