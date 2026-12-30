//! Plain text output formatter.

use std::{
    borrow::Cow,
    io::{self, Write},
};

use super::{Output, OutputContext, Results};
use crate::terminal::escape_line_breaks;

/// Plain text output formatter.
///
/// Elements without a value, such as those lacking the `--attribute`, are left out. A line with a
/// label, a file name or a selector name, stays one line: page content cannot forge another.
pub struct TextOutput {
    /// Whether to colorize output.
    pub color: bool,
}

impl Output for TextOutput {
    fn format_single(
        &self,
        writer: &mut dyn Write,
        results: Results<'_>,
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        for result in results.iter() {
            let Some(text) = result.printed() else { continue };
            if let Some(filename) = context.filename {
                self.write_label(writer, "35", filename, context)?;
                write_labelled(writer, text, context)?;
            } else {
                writer.write_all(context.controls.apply(text).as_bytes())?;
            }
            writer.write_all(&[context.delimiter])?;
        }
        Ok(())
    }

    fn format_named(
        &self,
        writer: &mut dyn Write,
        results: &[(&str, Results<'_>)],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        for &(name, results) in results {
            for result in results.iter() {
                let Some(text) = result.printed() else { continue };
                if let Some(filename) = context.filename {
                    self.write_label(writer, "35", filename, context)?;
                }
                self.write_label(writer, "36", name, context)?;
                write_labelled(writer, text, context)?;
                writer.write_all(&[context.delimiter])?;
            }
        }
        Ok(())
    }
}

/// Writes a part of a labelled record, on one line if newlines end the records.
fn write_labelled(
    writer: &mut dyn Write,
    text: &str,
    context: &OutputContext<'_>,
) -> io::Result<()> {
    let line =
        if context.delimiter == b'\n' { escape_line_breaks(text) } else { Cow::Borrowed(text) };
    writer.write_all(context.controls.apply(&line).as_bytes())
}

impl TextOutput {
    /// Writes `label: `, in the ANSI colour `ansi` if colour is on.
    fn write_label(
        &self,
        writer: &mut dyn Write,
        ansi: &str,
        label: &str,
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        if self.color {
            write!(writer, "\x1b[{ansi}m")?;
            write_labelled(writer, label, context)?;
            write!(writer, "\x1b[0m: ")
        } else {
            write_labelled(writer, label, context)?;
            write!(writer, ": ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::fixtures::{columns, context, missing, texts},
        *,
    };
    use crate::extract::Extraction;

    const PLAIN: TextOutput = TextOutput { color: false };

    fn single(results: &[Extraction], context: &OutputContext<'_>) -> String {
        let mut buf = Vec::new();
        PLAIN.format_single(&mut buf, Results::Ready(results), context).unwrap();
        String::from_utf8(buf).unwrap()
    }

    fn named(output: &TextOutput, context: &OutputContext<'_>) -> String {
        let results = [("title".into(), texts(&["Hello"])), ("link".into(), vec![missing()])];
        let mut buf = Vec::new();
        output.format_named(&mut buf, &columns(&results), context).unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn test_format_single() {
        assert_eq!(single(&texts(&["Hello", "World"]), &context(None)), "Hello\nWorld\n");
    }

    #[test]
    fn test_format_single_with_filename() {
        assert_eq!(single(&texts(&["Hello"]), &context(Some("test.html"))), "test.html: Hello\n");
    }

    #[test]
    fn test_format_single_null_delimiter() {
        let null = OutputContext { delimiter: b'\0', ..context(None) };

        assert_eq!(single(&texts(&["A", "B"]), &null), "A\0B\0");
    }

    #[test]
    fn test_only_labelled_newline_delimited_values_are_kept_on_one_line() {
        let value = texts(&["a\nb\u{2028}c"]);
        let null = |filename| OutputContext { delimiter: b'\0', ..context(filename) };

        assert_eq!(single(&value, &context(None)), "a\nb\u{2028}c\n");
        assert_eq!(single(&value, &context(Some("x\ny"))), "x\\ny: a\\nb\\u{2028}c\n");
        assert_eq!(single(&value, &null(Some("x"))), "x: a\nb\u{2028}c\0");
    }

    #[test]
    fn test_format_named() {
        assert_eq!(named(&PLAIN, &context(None)), "title: Hello\n");
    }

    #[test]
    fn test_format_named_null_delimiter_and_color() {
        let null = OutputContext { delimiter: b'\0', ..context(Some("a.html")) };

        assert_eq!(named(&PLAIN, &null), "a.html: title: Hello\0");
        assert_eq!(
            named(&TextOutput { color: true }, &null),
            "\x1b[35ma.html\x1b[0m: \x1b[36mtitle\x1b[0m: Hello\0"
        );
    }
}
