//! JSON output formatter.

use std::{
    collections::HashMap,
    io::{self, Write},
};

use serde_json::{Value, json};

use super::{Extraction, Output};

/// JSON output formatter.
pub struct JsonOutput {
    /// Whether to pretty-print the JSON.
    pub pretty: bool,
}

impl Output for JsonOutput {
    fn format_single(
        &self,
        writer: &mut dyn Write,
        results: &[Extraction],
        _filename: Option<&str>,
    ) -> io::Result<()> {
        self.write_value(writer, &to_array(results))
    }

    fn format_named(
        &self,
        writer: &mut dyn Write,
        results: &HashMap<String, Vec<Extraction>>,
        _filename: Option<&str>,
    ) -> io::Result<()> {
        let value: Value = results
            .iter()
            .map(|(name, extractions)| (name.clone(), to_array(extractions)))
            .collect();

        self.write_value(writer, &value)
    }
}

impl JsonOutput {
    fn write_value(&self, writer: &mut dyn Write, value: &Value) -> io::Result<()> {
        let output = if self.pretty {
            serde_json::to_string_pretty(value)
        } else {
            serde_json::to_string(value)
        }
        .map_err(io::Error::other)?;

        writeln!(writer, "{output}")
    }
}

/// Plain strings for text-only extractions, objects for those that carry markup.
fn to_array(results: &[Extraction]) -> Value {
    results
        .iter()
        .map(|e| if e.attrs.is_some() || e.html.is_some() { json!(e) } else { json!(e.text) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_single_simple() {
        let output = JsonOutput { pretty: false };
        let results = vec![
            Extraction { text: "Hello".into(), attrs: None, html: None },
            Extraction { text: "World".into(), attrs: None, html: None },
        ];

        let mut buf = Vec::new();
        output.format_single(&mut buf, &results, None).unwrap();
        let json_str = String::from_utf8(buf).unwrap();
        assert!(json_str.contains("[\"Hello\",\"World\"]"));
    }

    #[test]
    fn test_format_single_with_attrs() {
        let output = JsonOutput { pretty: false };
        let mut attrs = HashMap::new();
        attrs.insert("href".into(), "/page".into());
        let results = vec![Extraction {
            text: "Link".into(),
            attrs: Some(attrs),
            html: Some("<a href=\"/page\">Link</a>".into()),
        }];

        let mut buf = Vec::new();
        output.format_single(&mut buf, &results, None).unwrap();
        let json_str = String::from_utf8(buf).unwrap();
        assert!(json_str.contains("\"text\":\"Link\""));
        assert!(json_str.contains("\"attrs\""));
        assert!(json_str.contains("\"html\""));
    }

    #[test]
    fn test_either_kind_of_markup_yields_an_object() {
        let attrs = Extraction { text: "a".into(), attrs: Some(HashMap::new()), html: None };
        let html = Extraction { text: "h".into(), attrs: None, html: Some("<p>h</p>".into()) };

        assert_eq!(
            to_array(&[attrs, html]),
            json!([{ "text": "a", "attrs": {} }, { "text": "h", "html": "<p>h</p>" }])
        );
    }

    #[test]
    fn test_format_single_pretty() {
        let output = JsonOutput { pretty: true };
        let results = vec![Extraction { text: "Hello".into(), attrs: None, html: None }];

        let mut buf = Vec::new();
        output.format_single(&mut buf, &results, None).unwrap();
        let json_str = String::from_utf8(buf).unwrap();
        assert!(json_str.contains('\n'));
    }

    #[test]
    fn test_format_named() {
        let output = JsonOutput { pretty: false };
        let mut results = HashMap::new();
        results.insert(
            "title".into(),
            vec![Extraction { text: "Hello".into(), attrs: None, html: None }],
        );
        results.insert(
            "links".into(),
            vec![
                Extraction { text: "A".into(), attrs: None, html: None },
                Extraction { text: "B".into(), attrs: None, html: None },
            ],
        );

        let mut buf = Vec::new();
        output.format_named(&mut buf, &results, None).unwrap();
        let json_str = String::from_utf8(buf).unwrap();
        assert!(json_str.contains("\"title\":[\"Hello\"]"));
        assert!(json_str.contains("\"links\":[\"A\",\"B\"]"));
    }
}
