//! JSON output formatter.

use std::io::{self, Write};

use serde::{Serialize, Serializer};

use super::{Extraction, Output, OutputContext};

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
        results: &[Extraction],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        self.write_document(writer, Single(results), context.filename)
    }

    fn format_named(
        &self,
        writer: &mut dyn Write,
        results: &[(String, Vec<Extraction>)],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        self.write_document(writer, Named(results), context.filename)
    }
}

impl JsonOutput {
    fn write_document(
        &self,
        writer: &mut dyn Write,
        results: impl Serialize,
        filename: Option<&str>,
    ) -> io::Result<()> {
        match filename {
            Some(file) => self.write_json(writer, &FileDocument { file, results }),
            None => self.write_json(writer, &results),
        }
    }

    fn write_json(&self, writer: &mut dyn Write, document: &impl Serialize) -> io::Result<()> {
        let output = if self.pretty {
            serde_json::to_string_pretty(document)
        } else {
            serde_json::to_string(document)
        }
        .map_err(io::Error::other)?;

        writeln!(writer, "{output}")
    }
}

#[derive(Serialize)]
struct FileDocument<'a, T> {
    file: &'a str,
    results: T,
}

/// Matches of one selector: plain values for text-only extractions, objects for those with markup.
struct Single<'a>(&'a [Extraction]);

impl Serialize for Single<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter().map(Item::from))
    }
}

/// Named matches as a map in the order of the selectors, which `serde_json::Value` would sort.
struct Named<'a>(&'a [(String, Vec<Extraction>)]);

impl Serialize for Named<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(name, results)| (name, Single(results))))
    }
}

#[derive(Serialize)]
#[serde(untagged)]
enum Item<'a> {
    Value(Option<&'a str>),
    Element(&'a Extraction),
}

impl<'a> From<&'a Extraction> for Item<'a> {
    fn from(extraction: &'a Extraction) -> Self {
        if extraction.attrs.is_some() || extraction.html.is_some() {
            Self::Element(extraction)
        } else {
            Self::Value(extraction.text.as_deref())
        }
    }
}

#[cfg(test)]
mod tests {
    use scrape_core::Soup;

    use super::{
        super::fixtures::{context, missing, texts},
        *,
    };
    use crate::extract::OrderedAttributes;

    fn single(results: &[Extraction], filename: Option<&str>) -> String {
        let mut buf = Vec::new();
        JsonOutput { pretty: false }.format_single(&mut buf, results, &context(filename)).unwrap();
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
        let results = [Extraction {
            attrs: Some(OrderedAttributes(link.attrs().unwrap().clone())),
            html: Some("<a></a>".into()),
            text: Some("Link".into()),
        }];

        assert_eq!(
            single(&results, None),
            "[{\"attrs\":{\"title\":\"t\",\"href\":\"/page\"},\"html\":\"<a></a>\",\"text\":\"\
             Link\"}]\n"
        );
    }

    #[test]
    fn test_either_kind_of_markup_yields_an_object() {
        let attrs = Extraction { attrs: Some(OrderedAttributes::default()), ..missing() };
        let html = Extraction { html: Some("<p>h</p>".into()), ..missing() };

        assert_eq!(
            single(&[attrs, html, missing()], None),
            "[{\"attrs\":{},\"text\":null},{\"html\":\"<p>h</p>\",\"text\":null},null]\n"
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
            .format_single(&mut buf, &texts(&["Hello"]), &context(None))
            .unwrap();

        assert_eq!(String::from_utf8(buf).unwrap(), "[\n  \"Hello\"\n]\n");
    }

    #[test]
    fn test_format_named_keeps_the_given_order() {
        let results = [("title".into(), texts(&["Hello"])), ("links".into(), texts(&["A", "B"]))];

        let mut buf = Vec::new();
        JsonOutput { pretty: false }.format_named(&mut buf, &results, &context(None)).unwrap();

        assert_eq!(
            String::from_utf8(buf).unwrap(),
            "{\"title\":[\"Hello\"],\"links\":[\"A\",\"B\"]}\n"
        );
    }
}
