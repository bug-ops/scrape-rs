//! HTML fragment output formatter.

use std::io::{self, Write};

use super::{Extraction, Output, OutputContext};

/// HTML fragment output formatter.
///
/// Elements without a value, such as those lacking the `--attribute`, are left out.
pub struct HtmlOutput;

impl Output for HtmlOutput {
    fn format_single(
        &self,
        writer: &mut dyn Write,
        results: &[Extraction],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        for (result, text) in with_value(results) {
            if let Some(name) = context.filename {
                write_comment(writer, name)?;
                writer.write_all(&[context.delimiter])?;
            }
            write_fragment(writer, result, text, context.delimiter)?;
        }
        Ok(())
    }

    fn format_named(
        &self,
        writer: &mut dyn Write,
        results: &[(String, Vec<Extraction>)],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        if let Some(name) = context.filename {
            write_comment(writer, name)?;
            writer.write_all(&[context.delimiter])?;
        }

        for (name, extractions) in results {
            write_comment(writer, name)?;
            writer.write_all(&[context.delimiter])?;
            for (extraction, text) in with_value(extractions) {
                write_fragment(writer, extraction, text, context.delimiter)?;
            }
        }
        Ok(())
    }
}

fn with_value(results: &[Extraction]) -> impl Iterator<Item = (&Extraction, &str)> {
    results.iter().filter_map(|e| Some((e, e.text.as_deref()?)))
}

/// `--` is broken up so that a name cannot close the comment early.
fn write_comment(writer: &mut dyn Write, name: &str) -> io::Result<()> {
    write!(writer, "<!-- {} -->", name.replace("--", "- -"))
}

fn write_fragment(
    writer: &mut dyn Write,
    extraction: &Extraction,
    text: &str,
    delimiter: u8,
) -> io::Result<()> {
    writer.write_all(extraction.html.as_deref().unwrap_or(text).as_bytes())?;
    writer.write_all(&[delimiter])
}

#[cfg(test)]
mod tests {
    use super::{
        super::fixtures::{context, missing, texts},
        *,
    };

    fn single(results: &[Extraction], filename: Option<&str>) -> String {
        let mut buf = Vec::new();
        HtmlOutput.format_single(&mut buf, results, &context(filename)).unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn test_format_single_text() {
        assert_eq!(single(&texts(&["Hello"]), None), "Hello\n");
    }

    #[test]
    fn test_format_single_with_html() {
        let results = [Extraction {
            attrs: None,
            html: Some("<span>Hello</span>".into()),
            text: Some("Hello".into()),
        }];

        assert_eq!(single(&results, None), "<span>Hello</span>\n");
    }

    #[test]
    fn test_format_single_with_filename() {
        assert_eq!(single(&texts(&["Hello"]), Some("a--b.html")), "<!-- a- -b.html -->\nHello\n");
    }

    #[test]
    fn test_elements_without_a_value_are_left_out() {
        let results = [Extraction { html: Some("<a></a>".into()), ..missing() }];

        assert_eq!(single(&results, Some("a.html")), "");
    }

    #[test]
    fn test_format_named_keeps_the_group_order() {
        let results = [("title".into(), texts(&["Hello"])), ("link".into(), vec![missing()])];

        let mut buf = Vec::new();
        HtmlOutput.format_named(&mut buf, &results, &context(None)).unwrap();

        assert_eq!(String::from_utf8(buf).unwrap(), "<!-- title -->\nHello\n<!-- link -->\n");
    }
}
