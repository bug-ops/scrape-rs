//! JSON output formatter.

use std::io::{self, Write};

use serde::{Serialize, Serializer};

use super::{Output, OutputContext, Results};
use crate::terminal::{Controls, Notation, TerminalWriter};

/// Writes `document` and a newline, indented if `pretty`.
pub(super) fn write_line(
    writer: &mut dyn Write,
    document: &impl Serialize,
    pretty: bool,
    controls: Controls,
) -> io::Result<()> {
    // `serde_json` escapes C0 itself but leaves DEL, C1 and the bidirectional controls as they are.
    let json = TerminalWriter::new(&mut *writer, controls, Notation::Json);
    if pretty {
        serde_json::to_writer_pretty(json, document)?;
    } else {
        serde_json::to_writer(json, document)?;
    }
    writeln!(writer)
}

/// JSON output formatter.
///
/// Each input yields one document. A shown file name wraps it as `{"file", "results"}`.
pub struct JsonOutput {
    /// Whether to pretty-print the JSON.
    pub pretty: bool,
}

impl Output for JsonOutput {
    fn format_single(
        &self,
        writer: &mut dyn Write,
        results: Results<'_>,
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        self.write_document(writer, results, context)
    }

    fn format_named(
        &self,
        writer: &mut dyn Write,
        results: &[(&str, Results<'_>)],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        self.write_document(writer, Named(results), context)
    }
}

impl JsonOutput {
    fn write_document(
        &self,
        writer: &mut dyn Write,
        results: impl Serialize,
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        match context.filename {
            Some(file) => {
                let document = FileDocument { file, results };
                write_line(writer, &document, self.pretty, context.controls)
            }
            None => write_line(writer, &results, self.pretty, context.controls),
        }
    }
}

#[derive(Serialize)]
struct FileDocument<'a, T> {
    file: &'a str,
    results: T,
}

/// Named matches as a map in the order of the selectors, which `serde_json::Value` would sort.
struct Named<'a>(&'a [(&'a str, Results<'a>)]);

impl Serialize for Named<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().copied())
    }
}

#[cfg(test)]
mod tests {
    use scrape_core::Soup;

    use super::{
        super::fixtures::{columns, context, missing, texts},
        *,
    };
    use crate::extract::{Element, Extraction, OrderedAttributes};

    fn single(results: &[Extraction], filename: Option<&str>) -> String {
        let mut buf = Vec::new();
        JsonOutput { pretty: false }
            .format_single(&mut buf, Results::Ready(results), &context(filename))
            .unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn test_format_single_simple() {
        assert_eq!(single(&texts(&["Hello", "World"]), None), "[\"Hello\",\"World\"]\n");
    }

    #[test]
    fn test_format_single_with_attrs_in_source_order() {
        let soup = Soup::parse("<a title=\"t\" href=\"/page\">Link</a>");
        let link = soup.find("a").unwrap().unwrap();
        let results = [Extraction::Element(Element {
            attrs: Some(OrderedAttributes(
                link.attrs()
                    .unwrap()
                    .iter()
                    .map(|(name, value)| (name.into(), value.into()))
                    .collect(),
            )),
            html: Some("<a></a>".into()),
            text: Some(Some("Link".into())),
        })];

        assert_eq!(
            single(&results, None),
            "[{\"attrs\":{\"title\":\"t\",\"href\":\"/page\"},\"html\":\"<a></a>\",\"text\":\"\
             Link\"}]\n"
        );
    }

    #[test]
    fn test_an_element_is_an_object_and_a_missing_value_is_null() {
        let element = |attrs| {
            Extraction::Element(Element { attrs, html: Some("<p>h</p>".into()), text: Some(None) })
        };

        assert_eq!(
            single(&[element(Some(OrderedAttributes::default())), element(None), missing()], None),
            "[{\"attrs\":{},\"html\":\"<p>h</p>\",\"text\":null},{\"html\":\"<p>h</p>\",\"text\":\
             null},null]\n"
        );
    }

    #[test]
    fn test_a_shown_file_name_wraps_the_document() {
        assert_eq!(single(&[], Some("a.html")), "{\"file\":\"a.html\",\"results\":[]}\n");
    }

    #[test]
    fn test_format_single_pretty() {
        let mut buf = Vec::new();
        JsonOutput { pretty: true }
            .format_single(&mut buf, Results::Ready(&texts(&["Hello"])), &context(None))
            .unwrap();

        assert_eq!(String::from_utf8(buf).unwrap(), "[\n  \"Hello\"\n]\n");
    }

    #[test]
    fn test_format_named_keeps_the_given_order() {
        let results = [("title".into(), texts(&["Hello"])), ("links".into(), texts(&["A", "B"]))];

        let mut buf = Vec::new();
        JsonOutput { pretty: false }
            .format_named(&mut buf, &columns(&results), &context(None))
            .unwrap();

        assert_eq!(
            String::from_utf8(buf).unwrap(),
            "{\"title\":[\"Hello\"],\"links\":[\"A\",\"B\"]}\n"
        );
    }
}
