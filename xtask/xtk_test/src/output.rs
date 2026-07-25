use std::{
    fmt,
    io::{self, Write},
    sync::{Arc, Mutex},
};

use indicatif::TermLike;

#[derive(Clone)]
pub(super) struct SharedWriter {
    inner: Arc<Mutex<Box<dyn Write + Send>>>,
}

impl SharedWriter {
    pub(super) fn new(writer: impl Write + Send + 'static) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Box::new(writer))),
        }
    }

    pub(super) fn write_all(&self, bytes: &[u8]) -> io::Result<()> {
        self.lock()?.write_all(bytes)
    }

    pub(super) fn flush(&self) -> io::Result<()> {
        self.lock()?.flush()
    }

    fn lock(&self) -> io::Result<std::sync::MutexGuard<'_, Box<dyn Write + Send>>> {
        self.inner
            .lock()
            .map_err(|_| io::Error::other("output writer lock poisoned"))
    }
}

#[derive(Clone)]
pub(super) struct WriterTerminal {
    writer: SharedWriter,
    width: u16,
}

impl WriterTerminal {
    pub(super) fn new(writer: SharedWriter, width: u16) -> Self {
        Self { writer, width }
    }

    fn write_control(&self, control: impl AsRef<[u8]>) -> io::Result<()> {
        self.writer.write_all(control.as_ref())
    }
}

impl fmt::Debug for WriterTerminal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WriterTerminal")
            .field("width", &self.width)
            .finish_non_exhaustive()
    }
}

impl TermLike for WriterTerminal {
    fn width(&self) -> u16 {
        self.width
    }

    fn move_cursor_up(&self, lines: usize) -> io::Result<()> {
        self.write_control(format!("\x1b[{lines}A"))
    }

    fn move_cursor_down(&self, lines: usize) -> io::Result<()> {
        self.write_control(format!("\x1b[{lines}B"))
    }

    fn move_cursor_right(&self, columns: usize) -> io::Result<()> {
        self.write_control(format!("\x1b[{columns}C"))
    }

    fn move_cursor_left(&self, columns: usize) -> io::Result<()> {
        self.write_control(format!("\x1b[{columns}D"))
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
