//! Keeping the content of an input from controlling the terminal it is shown on.
//!
//! A page can spell any control character as a character reference, and a terminal obeys the
//! escape sequences built from them. Whatever is printed to a terminal therefore shows controls as
//! text, while pipes and files get the bytes unchanged. Line oriented output additionally keeps a
//! labelled value on its own line, whatever reads it.

use std::{
    borrow::Cow,
    fmt::{self, Display, Write as _},
    io::{self, ErrorKind, IsTerminal, Write},
    str,
};

/// What to do with the control characters written to one stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controls {
    /// Show them as text, because the reader is a terminal.
    Escape,
    /// Keep the bytes, for pipes and files.
    Keep,
}

/// How an escaped control character is spelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notation {
    /// `\x1b`, for people.
    Text,
    /// `\u009b`, which stays the same character inside a JSON string.
    Json,
}

impl Controls {
    /// What a stream needs.
    pub fn of(stream: &impl IsTerminal) -> Self {
        if stream.is_terminal() { Self::Escape } else { Self::Keep }
    }

    /// `text` as it may be written to the stream.
    pub fn apply(self, text: &str) -> Cow<'_, str> {
        match self {
            Self::Escape => escape(text, Notation::Text),
            Self::Keep => Cow::Borrowed(text),
        }
    }
}

/// The embeddings, overrides and isolates that reorder what a terminal shows.
const fn reorders_text(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// C0 except tab and newline, DEL, C1 and the bidirectional formatting characters.
const fn is_obeyed(c: char) -> bool {
    (c.is_control() && !matches!(c, '\t' | '\n')) || reorders_text(c)
}

/// Whether a reader of lines may end a line at `c`.
const fn breaks_line(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// `text` with every character that could end its line shown as an escape.
pub fn escape_line_breaks(text: &str) -> Cow<'_, str> {
    if !text.contains(breaks_line) {
        return Cow::Borrowed(text);
    }
    let escaped = fmt::from_fn(|f| {
        for c in text.chars() {
            match c {
                '\n' => f.write_str("\\n")?,
                '\r' => f.write_str("\\r")?,
                '\u{2028}' | '\u{2029}' => write!(f, "\\u{{{:x}}}", u32::from(c))?,
                c if breaks_line(c) => write!(f, "\\x{:02x}", u32::from(c))?,
                c => f.write_char(c)?,
            }
        }
        Ok(())
    });
    Cow::Owned(escaped.to_string())
}

fn escape(text: &str, notation: Notation) -> Cow<'_, str> {
    if !text.contains(is_obeyed) {
        return Cow::Borrowed(text);
    }
    let escaped = fmt::from_fn(|f| {
        for c in text.chars() {
            match notation {
                _ if !is_obeyed(c) => f.write_char(c)?,
                Notation::Text if reorders_text(c) => write!(f, "\\u{{{:x}}}", u32::from(c))?,
                Notation::Text => write!(f, "\\x{:02x}", u32::from(c))?,
                Notation::Json => write!(f, "\\u{:04x}", u32::from(c))?,
            }
        }
        Ok(())
    });
    Cow::Owned(escaped.to_string())
}

/// A writer that applies [`Controls`] to everything written through it.
///
/// Each `write` call has to hold whole UTF-8 characters, as those of `write!` and of `serde_json`
/// do, so it must not sit behind a buffer of its own input.
pub struct TerminalWriter<W> {
    inner: W,
    controls: Controls,
    notation: Notation,
}

impl<W: Write> TerminalWriter<W> {
    /// Wraps the stream the text goes to.
    pub const fn new(inner: W, controls: Controls, notation: Notation) -> Self {
        Self { inner, controls, notation }
    }
}

impl<W: Write> Write for TerminalWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.controls == Controls::Keep {
            return self.inner.write(buf);
        }
        let text = str::from_utf8(buf).map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;
        self.inner.write_all(escape(text, self.notation).as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Prints a diagnostic line to stderr. Its text may name files or echo content of an input.
pub fn report(message: impl Display) {
    eprintln!("{}", Controls::of(&io::stderr()).apply(&message.to_string()));
}

/// Prints a JSON document as one line of stderr, escaped so that it still parses.
pub fn report_json(document: &str) {
    let mut stderr = TerminalWriter::new(Vec::new(), Controls::of(&io::stderr()), Notation::Json);
    // Writing UTF-8 into a vector cannot fail.
    match stderr.write_all(document.as_bytes()) {
        Ok(()) => eprintln!("{}", String::from_utf8_lossy(&stderr.inner)),
        Err(e) => report(format_args!("Error: cannot report an error: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOSTILE: &str = "a\x1b]0;t\x07\r\x00\x7f\u{9b}2J\t\n\u{a0}é";

    #[test]
    fn test_controls_are_shown_as_text() {
        assert_eq!(
            Controls::Escape.apply(HOSTILE),
            "a\\x1b]0;t\\x07\\x0d\\x00\\x7f\\x9b2J\t\n\u{a0}é"
        );
    }

    #[test]
    fn test_bidirectional_controls_are_shown_on_a_terminal_only() {
        for c in ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}') {
            let text = format!("a{c}b");
            let code = u32::from(c);

            assert_eq!(Controls::Escape.apply(&text), format!("a\\u{{{code:x}}}b"));
            assert_eq!(Controls::Keep.apply(&text), text);
            assert_eq!(
                written(Controls::Escape, Notation::Json, &format!("\"{c}\"")),
                format!("\"\\u{code:04x}\"")
            );
        }
        // Their neighbours do not reorder anything.
        for c in ['\u{2029}', '\u{202f}', '\u{2065}', '\u{206a}'] {
            assert_eq!(Controls::Escape.apply(&c.to_string()), c.to_string());
        }
    }

    #[test]
    fn test_line_breaks_are_shown_as_text() {
        assert_eq!(
            escape_line_breaks("a\nb\r\x0b\x0c\x1c\x1d\x1e\u{85}\u{2028}\u{2029}\t\\n\x1b"),
            "a\\nb\\r\\x0b\\x0c\\x1c\\x1d\\x1e\\x85\\u{2028}\\u{2029}\t\\n\x1b"
        );
        assert!(matches!(escape_line_breaks("a\tb é"), Cow::Borrowed(_)));
    }

    #[test]
    fn test_text_without_controls_is_borrowed() {
        assert!(matches!(Controls::Escape.apply("a\tb\né 🚀"), Cow::Borrowed(_)));
        assert_eq!(Controls::Keep.apply(HOSTILE), HOSTILE);
    }

    fn written(controls: Controls, notation: Notation, text: &str) -> String {
        let mut buf = Vec::new();
        write!(TerminalWriter::new(&mut buf, controls, notation), "{text}").unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn test_the_writer_follows_the_controls_and_the_notation() {
        assert_eq!(written(Controls::Keep, Notation::Text, HOSTILE), HOSTILE);
        assert_eq!(written(Controls::Escape, Notation::Text, "\x1b[2J"), "\\x1b[2J");
        assert_eq!(
            written(Controls::Escape, Notation::Json, "\"\x7f\u{9b}\""),
            "\"\\u007f\\u009b\""
        );
    }

    #[test]
    fn test_a_character_cut_in_two_is_an_error_rather_than_passed_on() {
        let mut writer = TerminalWriter::new(Vec::new(), Controls::Escape, Notation::Text);

        let error = writer.write(&"\u{9b}".as_bytes()[..1]).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert_eq!(writer.inner, b"");
    }
}
