//! CSV output formatter.

use std::io::{self, Write};

use super::{Extraction, Output, OutputContext};

/// CSV output formatter.
///
/// A run is one table: the header goes before the first document, and a shown file name is the
/// first column.
pub struct CsvOutput;

impl Output for CsvOutput {
    fn format_single(
        &self,
        writer: &mut dyn Write,
        results: &[Extraction],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        let mut wtr = csv::Writer::from_writer(writer);

        if context.first_document {
            wtr.write_record(context.filename.map(|_| "file").into_iter().chain(["value"]))?;
        }

        for result in results {
            let value = result.text.as_deref().unwrap_or_default();
            wtr.write_record(context.filename.into_iter().chain([value]))?;
        }

        wtr.flush()
    }

    fn format_named(
        &self,
        writer: &mut dyn Write,
        results: &[(String, Vec<Extraction>)],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        let mut wtr = csv::Writer::from_writer(writer);

        if context.first_document {
            let names = results.iter().map(|(name, _)| name.as_str());
            wtr.write_record(context.filename.map(|_| "file").into_iter().chain(names))?;
        }

        let rows = results.iter().map(|(_, column)| column.len()).max().unwrap_or(0);

        for row in 0..rows {
            let cells = results.iter().map(|(_, column)| {
                column.get(row).and_then(|e| e.text.as_deref()).unwrap_or_default()
            });
            wtr.write_record(context.filename.into_iter().chain(cells))?;
        }

        wtr.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::fixtures::{context, missing, texts},
        *,
    };

    fn named(results: &[(String, Vec<Extraction>)], context: &OutputContext<'_>) -> String {
        let mut buf = Vec::new();
        CsvOutput.format_named(&mut buf, results, context).unwrap();
        String::from_utf8(buf).unwrap()
    }

    fn single(results: &[Extraction], context: &OutputContext<'_>) -> String {
        let mut buf = Vec::new();
        CsvOutput.format_single(&mut buf, results, context).unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn test_format_single() {
        assert_eq!(single(&texts(&["Hello", "World"]), &context(None)), "value\nHello\nWorld\n");
    }

    #[test]
    fn test_format_single_with_filename() {
        assert_eq!(
            single(&texts(&["Hello"]), &context(Some("test.html"))),
            "file,value\ntest.html,Hello\n"
        );
    }

    #[test]
    fn test_format_named_keeps_the_column_order() {
        let results =
            [("name".into(), texts(&["Alice", "Bob"])), ("age".into(), texts(&["30", "25"]))];

        assert_eq!(named(&results, &context(None)), "name,age\nAlice,30\nBob,25\n");
    }

    #[test]
    fn test_format_named_pads_short_and_missing_cells() {
        let results = [("name".into(), texts(&["Alice", "Bob"])), ("age".into(), vec![missing()])];

        assert_eq!(named(&results, &context(None)), "name,age\nAlice,\nBob,\n");
    }

    #[test]
    fn test_later_documents_have_no_header() {
        let results = [("t".into(), texts(&["x"]))];
        let later = OutputContext { first_document: false, ..context(Some("b.html")) };

        assert_eq!(named(&results, &later), "b.html,x\n");
        assert_eq!(single(&texts(&["x"]), &later), "b.html,x\n");
    }
}
