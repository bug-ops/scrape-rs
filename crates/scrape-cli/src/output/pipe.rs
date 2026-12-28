//! Writing to a pipe whose reader may stop early.

use std::io::{self, ErrorKind, Write};

/// Discards output once the reader has closed the pipe, as `head` does.
///
/// A closed pipe is a normal end of the output, not an error, so the run still reports its own
/// status; [`is_closed`](Self::is_closed) lets it stop early. Any other error is passed on.
pub struct PipeWriter<W> {
    inner: W,
    closed: bool,
}

impl<W: Write> PipeWriter<W> {
    /// Wraps the writer the output goes to.
    pub const fn new(inner: W) -> Self {
        Self { inner, closed: false }
    }

    /// Whether the reader is gone, so that producing further output is pointless.
    pub const fn is_closed(&self) -> bool {
        self.closed
    }

    fn absorb<T>(&mut self, result: io::Result<T>, discarded: T) -> io::Result<T> {
        match result {
            Err(e) if e.kind() == ErrorKind::BrokenPipe => {
                self.closed = true;
                Ok(discarded)
            }
            other => other,
        }
    }
}

impl<W: Write> Write for PipeWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.closed {
            return Ok(buf.len());
        }
        let result = self.inner.write(buf);
        self.absorb(result, buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.closed {
            return Ok(());
        }
        let result = self.inner.flush();
        self.absorb(result, ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Accepts `budget` writes, then fails every call with `kind`.
    struct Failing {
        budget: usize,
        calls: usize,
        kind: ErrorKind,
    }

    impl Write for Failing {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.calls += 1;
            if self.calls > self.budget {
                return Err(self.kind.into());
            }
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(self.kind.into())
        }
    }

    #[test]
    fn test_nothing_reaches_a_closed_pipe_again() {
        let mut writer =
            PipeWriter::new(Failing { budget: 1, calls: 0, kind: ErrorKind::BrokenPipe });

        for _ in 0..3 {
            writer.write_all(b"line\n").unwrap();
        }
        writer.flush().unwrap();

        assert_eq!(writer.inner.calls, 2);
    }

    #[test]
    fn test_a_pipe_closed_at_flush_is_not_an_error() {
        let mut writer =
            PipeWriter::new(Failing { budget: 1, calls: 0, kind: ErrorKind::BrokenPipe });

        writer.flush().unwrap();

        assert!(writer.closed);
    }

    #[test]
    fn test_other_errors_are_passed_on() {
        let mut writer =
            PipeWriter::new(Failing { budget: 0, calls: 0, kind: ErrorKind::StorageFull });

        assert_eq!(writer.write(b"x").unwrap_err().kind(), ErrorKind::StorageFull);
        assert_eq!(writer.flush().unwrap_err().kind(), ErrorKind::StorageFull);
    }
}
