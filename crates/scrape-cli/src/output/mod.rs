//! Output formatting for extraction results.

mod bounded;
mod csv;
mod html;
mod json;
mod pipe;
mod record;
mod text;

use std::io::{self, Write};

pub use self::{
    bounded::format_within,
    csv::{CsvOutput, Formulas},
    html::HtmlOutput,
    json::JsonOutput,
    pipe::PipeWriter,
    record::RecordFormat,
    text::TextOutput,
};
use crate::{
    extract::{Extractor, Matches, Results, Selection},
    terminal::Controls,
};

/// Where one document of results stands in the output of a run.
#[derive(Debug, Clone, Copy)]
pub struct OutputContext<'a> {
    /// The input file, if its name is to be shown.
    pub filename: Option<&'a str>,
    /// The byte that ends each record of text and HTML output.
    pub delimiter: u8,
    /// Whether nothing was written before, so that headers belong here.
    pub first_document: bool,
    /// What to do with control characters in content, labels and file names.
    pub controls: Controls,
}

/// Trait for output formatters.
///
/// Uses `&mut dyn Write` instead of generics to allow dynamic dispatch.
pub trait Output: Sync {
    /// Writes what precedes the first document of a run, for formats that have a header.
    ///
    /// The `format` methods call it themselves where the context asks for it.
    ///
    /// # Errors
    ///
    /// Returns an IO error if writing fails.
    fn write_header(
        &self,
        _writer: &mut dyn Write,
        _columns: &[&str],
        _context: &OutputContext<'_>,
    ) -> io::Result<()> {
        Ok(())
    }

    /// Format single selector results.
    ///
    /// # Errors
    ///
    /// Returns an IO error if writing fails.
    fn format_single(
        &self,
        writer: &mut dyn Write,
        results: Results<'_>,
        context: &OutputContext<'_>,
    ) -> io::Result<()>;

    /// Format named selector results.
    ///
    /// # Errors
    ///
    /// Returns an IO error if writing fails.
    fn format_named(
        &self,
        writer: &mut dyn Write,
        results: &[(&str, Results<'_>)],
        context: &OutputContext<'_>,
    ) -> io::Result<()>;

    /// Format results in the shape the query produced them.
    ///
    /// # Errors
    ///
    /// Returns an IO error if writing fails.
    fn format(
        &self,
        writer: &mut dyn Write,
        extractor: &Extractor<'_>,
        matches: &Matches,
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        match &matches.selection {
            Selection::Single(ids) => {
                self.format_single(writer, extractor.results(&matches.page, ids), context)
            }
            Selection::Named(selections) => {
                let results: Vec<_> = selections
                    .iter()
                    .map(|(name, ids)| (name.as_str(), extractor.results(&matches.page, ids)))
                    .collect();
                self.format_named(writer, &results, context)
            }
        }
    }
}

/// Contexts and results the formatter tests share.
#[cfg(test)]
mod fixtures {
    use super::{OutputContext, Results};
    use crate::{extract::Extraction, terminal::Controls};

    /// The first document of a run, newline delimited, for a pipe.
    pub const fn context(filename: Option<&str>) -> OutputContext<'_> {
        OutputContext { filename, delimiter: b'\n', first_document: true, controls: Controls::Keep }
    }

    /// Named values as the formatters take them.
    pub fn columns(values: &[(String, Vec<Extraction>)]) -> Vec<(&str, Results<'_>)> {
        values.iter().map(|(name, values)| (name.as_str(), Results::Ready(values))).collect()
    }

    pub fn texts(values: &[&str]) -> Vec<Extraction> {
        values.iter().map(|value| Extraction::Value(Some((*value).into()))).collect()
    }

    pub fn missing() -> Extraction {
        Extraction::Value(None)
    }
}

#[cfg(test)]
mod tests {
    use super::{fixtures::context, *};
    use crate::{
        args::NamedSelector,
        document::TextStyle,
        extract::{Capture, JsonKeys, Query, Source, tests::RENDERED},
        input::Markup,
    };

    const TEXT: TextOutput = TextOutput { color: false };
    const JSON: JsonOutput = JsonOutput { pretty: true };
    const CSV: CsvOutput = CsvOutput { formulas: Formulas::Keep };
    const ELEMENT: Capture = Capture::Element(JsonKeys::ALL);
    const FORMATS: [(&dyn Output, Capture); 4] = [
        (&TEXT, Capture::Value),
        (&JSON, ELEMENT),
        (&HtmlOutput, Capture::Fragment),
        (&CSV, Capture::Value),
    ];

    /// ESC, BEL, CR, DEL and U+009B as a page can spell them. A reference to U+009B would be read
    /// as windows-1252, so that one is written raw.
    const HOSTILE: &str = "&#27;]0;t&#7;&#13;&#127;\u{9b}2J";

    fn render(
        output: &dyn Output,
        capture: Capture,
        attribute: Option<&str>,
        named: bool,
        context: &OutputContext<'_>,
    ) -> String {
        let html = format!(
            "<p id=\"{HOSTILE}\" class=\"{HOSTILE}\" title=\"{HOSTILE}\">{HOSTILE}</p><p\x1b \
             title=x>y</p\x1b>"
        );
        let selectors = ["p", "p\\1b "].map(|selector| NamedSelector {
            name: format!("\x1b[2J{selector}"),
            selector: selector.into(),
        });
        let query = if named { Query::named(&selectors) } else { Query::single("p, p\\1b ") };
        let source =
            attribute.map_or_else(|| Source::Text(TextStyle::default()), Source::Attribute);
        let extractor = Extractor { query: query.unwrap(), source, limit: None, capture };
        let matches = extractor.extract(Markup::Html, &html).unwrap();

        let mut buf = Vec::new();
        output.format(&mut buf, &extractor, &matches, context).unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn test_no_format_passes_a_control_to_a_terminal() {
        let terminal = OutputContext {
            controls: Controls::Escape,
            ..context(Some("\x1b\x07\r\x7f\u{9b}.html"))
        };
        for (output, capture) in FORMATS {
            for (attribute, named) in [(None, false), (None, true), (Some("title"), false)] {
                let out = render(output, capture, attribute, named, &terminal);

                assert!(
                    !out.contains(|c: char| c.is_control() && c != '\n' && c != '\t'),
                    "{capture:?} {attribute:?} {named}: {out:?}"
                );
                assert!(out.contains('\\'), "{out:?}");
            }
        }
    }

    #[test]
    fn test_a_pipe_gets_the_bytes_unchanged() {
        let pipe = context(Some("\x1b.html"));
        for (output, capture) in FORMATS {
            let out = render(output, capture, None, false, &pipe);

            assert!(out.contains("\x7f\u{9b}2J"), "{capture:?}: {out:?}");
            // `serde_json` escapes C0 whatever reads it.
            assert_eq!(out.contains('\x1b'), capture != ELEMENT, "{out:?}");
        }
    }

    #[test]
    fn test_escaped_json_holds_the_same_values() {
        let terminal = OutputContext { controls: Controls::Escape, ..context(Some("\u{9b}")) };
        let parsed = |context: &OutputContext<'_>| -> serde_json::Value {
            serde_json::from_str(&render(&JSON, ELEMENT, None, true, context)).unwrap()
        };

        assert_eq!(parsed(&terminal), parsed(&context(Some("\u{9b}"))));
    }

    /// Fails every write, as a full disk does.
    struct Broken;

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::StorageFull.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::StorageFull.into())
        }
    }

    #[test]
    fn test_later_matches_are_not_rendered_once_writing_fails() {
        // Each value exceeds the buffer of the CSV writer.
        let html = format!("<p>{}</p>", "x".repeat(16 * 1024)).repeat(8);
        let columns =
            ["a", "b"].map(|name| NamedSelector { name: name.into(), selector: "p".into() });

        for (output, capture) in FORMATS {
            for (query, most) in [(Query::single("p"), 1), (Query::named(&columns), 2)] {
                let extractor = Extractor {
                    query: query.unwrap(),
                    source: Source::Text(TextStyle::default()),
                    limit: None,
                    capture,
                };
                let matches = extractor.extract(Markup::Html, &html).unwrap();
                RENDERED.set(0);

                let result = output.format(&mut Broken, &extractor, &matches, &context(None));

                assert!(result.is_err(), "{capture:?}");
                assert!(RENDERED.get() <= most, "{capture:?}: {}", RENDERED.get());
            }
        }
    }
}
