//! Plain text output formatter.

use std::io::{self, Write};

use super::{Output, OutputContext, Results};

/// Plain text output formatter.
///
/// Elements without a value, such as those lacking the `--attribute`, are left out.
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
                self.write_label(writer, "35", &context.controls.apply(filename))?;
            }
            writer.write_all(context.controls.apply(text).as_bytes())?;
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
                    self.write_label(writer, "35", &context.controls.apply(filename))?;
                }
                self.write_label(writer, "36", &context.controls.apply(name))?;
                writer.write_all(context.controls.apply(text).as_bytes())?;
                writer.write_all(&[context.delimiter])?;
            }
        }
        Ok(())
    }
}

impl TextOutput {
    /// Writes `label: `, in the ANSI colour `ansi` if colour is on.
    fn write_label(&self, writer: &mut dyn Write, ansi: &str, label: &str) -> io::Result<()> {
        if self.color {
            write!(writer, "\x1b[{ansi}m{label}\x1b[0m: ")
        } else {
            write!(writer, "{label}: ")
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
