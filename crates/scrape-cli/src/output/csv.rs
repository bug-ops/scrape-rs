//! CSV output formatter.

use std::io::{self, Write};

use super::{Output, OutputContext, Results};
use crate::extract::Extraction;

/// CSV output formatter.
///
/// A run is one table: the header goes before the first document, and a shown file name is the
/// first column.
pub struct CsvOutput;

impl Output for CsvOutput {
    fn write_header(
        &self,
        writer: &mut dyn Write,
        columns: &[&str],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        let mut wtr = csv::Writer::from_writer(writer);
        let file = context.filename.map(|_| "file");
        let columns: Vec<_> = columns.iter().map(|name| context.controls.apply(name)).collect();
        wtr.write_record(file.into_iter().chain(columns.iter().map(AsRef::as_ref)))?;
        wtr.flush()
    }

    fn format_single(
        &self,
        writer: &mut dyn Write,
        results: Results<'_>,
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        if context.first_document {
            self.write_header(writer, &["value"], context)?;
        }
        let mut wtr = csv::Writer::from_writer(writer);
        let filename = context.filename.map(|name| context.controls.apply(name));

        for result in results.iter() {
            let value = context.controls.apply(result.printed().unwrap_or_default());
            wtr.write_record(filename.as_deref().into_iter().chain([&*value]))?;
        }

        wtr.flush()
    }

    fn format_named(
        &self,
        writer: &mut dyn Write,
        results: &[(&str, Results<'_>)],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        if context.first_document {
            let names: Vec<_> = results.iter().map(|&(name, _)| name).collect();
            self.write_header(writer, &names, context)?;
        }
        let mut wtr = csv::Writer::from_writer(writer);
        let filename = context.filename.map(|name| context.controls.apply(name));

        let rows = results.iter().map(|(_, column)| column.len()).max().unwrap_or(0);

        for row in 0..rows {
            let found: Vec<_> = results.iter().map(|(_, column)| column.get(row)).collect();
            let cells: Vec<_> = found
                .iter()
                .map(|result| {
                    let value = result.as_deref().and_then(Extraction::printed);
                    context.controls.apply(value.unwrap_or_default())
                })
                .collect();
            let record = filename.as_deref().into_iter().chain(cells.iter().map(AsRef::as_ref));
            wtr.write_record(record)?;
        }

        wtr.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::fixtures::{columns, context, missing, texts},
        *,
    };

    fn named(results: &[(String, Vec<Extraction>)], context: &OutputContext<'_>) -> String {
        let mut buf = Vec::new();
        CsvOutput.format_named(&mut buf, &columns(results), context).unwrap();
        String::from_utf8(buf).unwrap()
    }

    fn single(results: &[Extraction], context: &OutputContext<'_>) -> String {
        let mut buf = Vec::new();
        CsvOutput.format_single(&mut buf, Results::Ready(results), context).unwrap();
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
