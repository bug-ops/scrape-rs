//! Formatting a document ahead of its turn in the output, within a memory budget.

use std::io::{self, Write};

/// What `format` writes, or `None` if that is more than `limit` bytes.
///
/// # Errors
///
/// Returns the error of `format` unless the limit caused it.
pub fn format_within(
    limit: usize,
    format: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<Option<Vec<u8>>> {
    let mut buffer = Bounded { bytes: Vec::new(), limit, overflowed: false };
    let result = format(&mut buffer);
    if buffer.overflowed {
        return Ok(None);
    }
    result.map(|()| Some(buffer.bytes))
}

/// A buffer that fails the first write past its limit and remembers it, as not every formatter
/// passes the error on unchanged.
struct Bounded {
    bytes: Vec<u8>,
    limit: usize,
    overflowed: bool,
}

impl Write for Bounded {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.overflowed |= buf.len() > self.limit - self.bytes.len();
        if self.overflowed {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_output_up_to_the_limit_is_returned() {
        let formatted = format_within(4, |w| w.write_all(b"abcd")).unwrap();

        assert_eq!(formatted.as_deref(), Some(&b"abcd"[..]));
    }

    #[test]
    fn test_output_past_the_limit_is_dropped_whatever_the_formatter_reports() {
        for report in [io::Result::Ok(()), Err(io::Error::other("wrapped"))] {
            let formatted = format_within(4, |w| {
                w.write_all(b"abc")?;
                assert!(w.write_all(b"de").is_err());
                assert!(w.write_all(b"f").is_err());
                report
            });

            assert_eq!(formatted.unwrap(), None);
        }
    }

    #[test]
    fn test_other_errors_are_passed_on() {
        let error = format_within(4, |_| Err(io::ErrorKind::InvalidData.into())).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}
