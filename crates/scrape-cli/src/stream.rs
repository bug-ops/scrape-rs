//! `--stream`: attribute values printed while the input is read, without building a document.

use std::{
    io::{self, ErrorKind, Read},
    ops::ControlFlow,
    str,
    sync::mpsc,
};

use scrape_core::{Error, StreamingConfig, StreamingSoup, state};

use crate::{
    extract::{Extraction, Query},
    failure::Failure,
};

/// Bytes read at a time; the matches of one chunk are all that is held back.
const CHUNK_LEN: usize = 64 * 1024;

/// Why streaming one input ended early.
#[derive(Debug, thiserror::Error)]
pub enum StreamError {
    /// The output cannot be written, so no later input can be reported either.
    #[error(transparent)]
    Output(io::Error),
    /// This input cannot be read or parsed.
    #[error(transparent)]
    Input(#[from] Failure),
}

/// A streaming error over one input.
fn input_failure(error: Error) -> Failure {
    match error {
        Error::StreamingMemoryLimit { .. } => Failure::Limit(error.into()),
        other => Failure::input(other),
    }
}

/// How streaming one input ended without an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Streamed {
    /// The input was read to its end; `found` tells whether there was any value.
    Complete { found: bool },
    /// `emit` took some values and asked for no more, so the rest was left unread.
    Stopped,
}

/// The attribute to take from every start tag that matches a selector.
#[derive(Debug)]
pub struct Stream<'a> {
    selector: &'a str,
    attribute: &'a str,
}

impl<'a> Stream<'a> {
    /// Checks the selector, so that a rejected one is reported once and before any input is read.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Selector`] if the selector is invalid or the streaming parser does not
    /// support it.
    pub fn new(selector: &'a str, attribute: &'a str) -> Result<Self, Failure> {
        Query::single(selector)?;
        let stream = Self { selector, attribute };
        if let Err(error) = stream.parser(mpsc::channel().0) {
            let message = format!(
                "the selector '{selector}' is not supported with --stream: {:#}",
                anyhow::Error::from(error)
            );
            return Err(Failure::selector(selector, message, None));
        }
        Ok(stream)
    }

    /// A parser that sends the value of each match into `values`.
    fn parser(
        &self,
        values: mpsc::Sender<String>,
    ) -> scrape_core::Result<StreamingSoup<state::Processing>> {
        let attribute = self.attribute.to_owned();
        // The input is checked to be UTF-8, so a `meta` declaration must not change the decoder.
        let mut soup = StreamingSoup::with_config(StreamingConfig::new().encoding("utf-8"));
        soup.on_element(self.selector, move |element| {
            element.get_attribute(&attribute).map_or(Ok(()), |value| {
                values.send(value).map_err(|e| scrape_core::Error::handler_error(e.to_string()))
            })
        })?;
        Ok(soup.start())
    }

    /// Reads `input` and passes the values to `emit` as their tags are read, until the input ends
    /// or `emit` breaks.
    ///
    /// The input has to be UTF-8, as for a document read without `--encoding`.
    ///
    /// # Errors
    ///
    /// Returns [`StreamError::Input`] if reading or parsing fails or the input is not UTF-8, after
    /// the values found before it were emitted, and [`StreamError::Output`] if `emit` fails.
    pub fn run(
        &self,
        input: &mut dyn Read,
        emit: &mut dyn FnMut(&[Extraction]) -> io::Result<ControlFlow<()>>,
    ) -> Result<Streamed, StreamError> {
        let (sender, values) = mpsc::channel();
        let mut parser = self.parser(sender).map_err(input_failure)?;
        let mut found = false;
        let mut drain = || {
            let batch: Vec<_> =
                values.try_iter().map(|value| Extraction::Value(Some(value))).collect();
            if batch.is_empty() {
                return Ok(ControlFlow::Continue(()));
            }
            found = true;
            emit(&batch).map_err(StreamError::Output)
        };

        let mut chunk = vec![0; CHUNK_LEN];
        // Bytes of a character that the previous read split, kept at the start of `chunk`.
        let mut pending = 0;
        loop {
            let len = match input.read(&mut chunk[pending..]) {
                Ok(0) => break,
                Ok(len) => pending + len,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(Failure::input(e).into()),
            };
            // The parser would replace bytes that are not UTF-8, so only checked ones reach it.
            let (valid, invalid) = match str::from_utf8(&chunk[..len]) {
                Ok(_) => (len, false),
                Err(e) => (e.valid_up_to(), e.error_len().is_some()),
            };
            let written = parser.write(&chunk[..valid]);
            let flow = drain()?;
            written.map_err(input_failure)?;
            if flow.is_break() {
                return Ok(Streamed::Stopped);
            }
            if invalid {
                return Err(not_utf8());
            }
            chunk.copy_within(valid..len, 0);
            pending = len - valid;
        }
        if pending > 0 {
            return Err(not_utf8());
        }
        let ended = parser.end();
        let flow = drain()?;
        ended.map_err(input_failure)?;

        Ok(if flow.is_break() { Streamed::Stopped } else { Streamed::Complete { found } })
    }
}

/// Worded as the error of [`io::Read::read_to_string`], which reads a document.
fn not_utf8() -> StreamError {
    let error = io::Error::new(ErrorKind::InvalidData, "stream did not contain valid UTF-8");
    StreamError::Input(Failure::input(error))
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    /// One item per batch handed to `emit`.
    fn batches(
        selector: &str,
        input: &mut dyn Read,
    ) -> (Vec<Vec<String>>, Result<Streamed, String>) {
        let stream = Stream::new(selector, "href").unwrap();
        let mut batches = Vec::new();
        let result = stream.run(input, &mut |values| {
            batches
                .push(values.iter().filter_map(Extraction::printed).map(str::to_owned).collect());
            Ok(ControlFlow::Continue(()))
        });
        (batches, result.map_err(|e| e.to_string()))
    }

    /// Hands out one part per read, then fails or ends.
    struct Parts(Vec<io::Result<&'static [u8]>>);

    impl Read for Parts {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Ok(0);
            }
            let part = self.0.remove(0)?;
            buf[..part.len()].copy_from_slice(part);
            Ok(part.len())
        }
    }

    #[test]
    fn test_each_chunk_emits_its_matches_and_tags_may_be_split() {
        let mut input = Parts(vec![
            Ok(b"<a href=1><a hr"),
            Err(ErrorKind::Interrupted.into()),
            Ok(b"ef=2><a>"),
        ]);

        let (batches, result) = batches("a", &mut input);

        assert_eq!(batches, [["1"], ["2"]]);
        assert_eq!(result, Ok(Streamed::Complete { found: true }));
    }

    #[test]
    fn test_a_read_error_keeps_the_values_before_it() {
        let mut input = Parts(vec![Ok(b"<a href=1>"), Err(io::Error::other("connection reset"))]);

        let (batches, result) = batches("a", &mut input);

        assert_eq!(batches, [["1"]]);
        assert_eq!(result, Err("connection reset".into()));
    }

    #[test]
    fn test_an_element_without_the_attribute_is_no_value() {
        let (batches, result) = batches("a", &mut &b"<a>x</a>"[..]);

        assert_eq!(batches, [] as [Vec<String>; 0]);
        assert_eq!(result, Ok(Streamed::Complete { found: false }));
    }

    #[test]
    fn test_characters_may_be_split_between_reads() {
        let mut input =
            Parts(vec![Ok(b"<a href=\xf0"), Ok(b"\x9f"), Ok(b"\x98\x80\xc3"), Ok(b"\xa9>")]);

        let (batches, result) = batches("a", &mut input);

        assert_eq!(batches, [["\u{1f600}\u{e9}"]]);
        assert_eq!(result, Ok(Streamed::Complete { found: true }));
    }

    #[test]
    fn test_a_meta_charset_does_not_change_how_utf8_is_read() {
        let html = "<meta charset=windows-1251><a href=\"caf\u{e9}\">";

        let (batches, result) = batches("a", &mut html.as_bytes());

        assert_eq!(batches, [["caf\u{e9}"]]);
        assert_eq!(result, Ok(Streamed::Complete { found: true }));
    }

    #[test]
    fn test_input_that_is_not_utf8_fails_after_the_values_before_it() {
        for parts in [
            // An invalid byte, a split character that goes wrong, and one cut off by the end.
            vec![Ok(&b"<a href=1><a href=\xe9>"[..])],
            vec![Ok(&b"<a href=1>\xc3"[..]), Ok(&b"<a href=2>"[..])],
            vec![Ok(&b"<a href=1>"[..]), Ok(&b"\xf0\x9f"[..])],
        ] {
            let (batches, result) = batches("a", &mut Parts(parts));

            assert_eq!(batches, [["1"]]);
            assert_eq!(result, Err("stream did not contain valid UTF-8".into()));
        }
    }

    #[test]
    fn test_nothing_more_is_read_once_emit_breaks() {
        let stream = Stream::new("a", "href").unwrap();
        let mut input = Parts(vec![Ok(b"<a href=1>"), Ok(b"<a href=2>")]);

        let result = stream.run(&mut input, &mut |_| Ok(ControlFlow::Break(())));

        assert_eq!(result.unwrap(), Streamed::Stopped);
        assert_eq!(input.0.len(), 1);
    }

    #[test]
    fn test_an_emit_error_is_an_output_error() {
        let stream = Stream::new("a", "href").unwrap();

        let error = stream
            .run(&mut &b"<a href=1>"[..], &mut |_| Err(ErrorKind::StorageFull.into()))
            .unwrap_err();

        assert_matches!(error, StreamError::Output(_), "{error:?}");
    }

    #[test]
    fn test_selectors_the_parser_cannot_use_are_rejected_up_front() {
        for selector in ["[[[", "input:checked", ":is(a, p)"] {
            assert!(Stream::new(selector, "href").is_err(), "{selector}");
        }
    }

    #[test]
    fn test_the_memory_limit_is_a_limit_failure() {
        let limit = input_failure(Error::StreamingMemoryLimit { max_memory: 1 });

        assert_matches!(limit, Failure::Limit(_));
    }
}
