//! CSV output formatter.

use std::{
    borrow::Cow,
    io::{self, Write},
};

use super::{Output, OutputContext, Results};
use crate::{extract::Extraction, terminal::Controls};

/// What to do with a cell that a spreadsheet would evaluate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formulas {
    /// Write the value as it is.
    Keep,
    /// Prefix `'`, so that it is read as text.
    Escape,
}

/// The first characters of a cell that a spreadsheet may evaluate, the full-width forms included.
const FORMULA_SIGNS: [char; 8] =
    ['=', '+', '-', '@', '\u{ff1d}', '\u{ff0b}', '\u{ff0d}', '\u{ff20}'];

impl Formulas {
    fn cell(self, value: &str, controls: Controls) -> Cow<'_, str> {
        if self == Self::Keep {
            return controls.apply(value);
        }
        match neutralize(value) {
            Cow::Borrowed(value) => controls.apply(value),
            Cow::Owned(value) => Cow::Owned(controls.apply(&value).into_owned()),
        }
    }
}

/// Characters a reader may drop from the start of a cell without dropping what follows: the quote
/// that opens a field, NUL and the byte order mark.
const IGNORED: [char; 3] = ['"', '\0', '\u{feff}'];

/// `value` with `'` wherever a spreadsheet may start a formula: at the start of the cell, and after
/// each `;` or line break, where an import that splits there starts another cell. The `'` goes
/// before [`IGNORED`] characters and spaces that an import may trim, so that none of them hides the
/// sign.
fn neutralize(value: &str) -> Cow<'_, str> {
    let parts = || value.split_inclusive([';', '\r', '\n']).enumerate();
    let starts_formula = |(index, part): (usize, &str)| {
        let bare = part.trim_start_matches(IGNORED);
        bare.starts_with('\t')
            || index == 0 && bare.starts_with(['\r', '\n'])
            || bare
                .trim_start_matches(|c: char| c.is_whitespace() || IGNORED.contains(&c))
                .starts_with(FORMULA_SIGNS)
    };
    if !parts().any(starts_formula) {
        return Cow::Borrowed(value);
    }
    let mut safe = String::with_capacity(value.len() + 1);
    for (index, part) in parts() {
        if starts_formula((index, part)) {
            safe.push('\'');
        }
        safe.push_str(part);
    }
    Cow::Owned(safe)
}

/// Writes one row of `values`, after the file name if it is shown.
pub(super) fn write_row<'a, W: Write>(
    wtr: &mut csv::Writer<W>,
    formulas: Formulas,
    context: &OutputContext<'_>,
    values: impl Iterator<Item = &'a str>,
) -> io::Result<()> {
    let filename = context.filename.map(|name| formulas.cell(name, context.controls));
    let cells: Vec<_> = values.map(|value| formulas.cell(value, context.controls)).collect();
    wtr.write_record(filename.iter().chain(&cells).map(AsRef::<str>::as_ref))?;
    Ok(())
}

/// Writes the header row, with a `file` column if file names are shown.
pub(super) fn write_cells(
    writer: &mut dyn Write,
    formulas: Formulas,
    columns: &[&str],
    context: &OutputContext<'_>,
) -> io::Result<()> {
    let mut wtr = csv::Writer::from_writer(writer);
    let file = context.filename.map(|_| Cow::Borrowed("file"));
    let columns: Vec<_> =
        columns.iter().map(|name| formulas.cell(name, context.controls)).collect();
    wtr.write_record(file.iter().chain(&columns).map(AsRef::<str>::as_ref))?;
    wtr.flush()
}

/// CSV output formatter.
///
/// A run is one table: the header goes before the first document, and a shown file name is the
/// first column.
pub struct CsvOutput {
    /// What to do with cells that start a formula.
    pub formulas: Formulas,
}

impl Output for CsvOutput {
    fn write_header(
        &self,
        writer: &mut dyn Write,
        columns: &[&str],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        write_cells(writer, self.formulas, columns, context)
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

        for result in results.iter() {
            let value = result.printed().unwrap_or_default();
            write_row(&mut wtr, self.formulas, context, std::iter::once(value))?;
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

        let rows = results.iter().map(|(_, column)| column.len()).max().unwrap_or(0);

        for row in 0..rows {
            let found: Vec<_> = results.iter().map(|(_, column)| column.get(row)).collect();
            let cells = found
                .iter()
                .map(|result| result.as_deref().and_then(Extraction::printed).unwrap_or_default());
            write_row(&mut wtr, self.formulas, context, cells)?;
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

    const CSV: CsvOutput = CsvOutput { formulas: Formulas::Keep };

    fn named(results: &[(String, Vec<Extraction>)], context: &OutputContext<'_>) -> String {
        let mut buf = Vec::new();
        CSV.format_named(&mut buf, &columns(results), context).unwrap();
        String::from_utf8(buf).unwrap()
    }

    fn single(results: &[Extraction], context: &OutputContext<'_>) -> String {
        let mut buf = Vec::new();
        CSV.format_single(&mut buf, Results::Ready(results), context).unwrap();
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
    fn test_formulas_are_prefixed_only_when_asked() {
        let results = [("=n".into(), texts(&["=1", "+2", "-3", "@x", "\tx", "\rx", "a=b", " =c"]))];
        let escaping = CsvOutput { formulas: Formulas::Escape };
        let mut buf = Vec::new();

        escaping.format_named(&mut buf, &columns(&results), &context(Some("-f"))).unwrap();

        assert_eq!(
            String::from_utf8(buf).unwrap(),
            "file,'=n\n'-f,'=1\n'-f,'+2\n'-f,'-3\n'-f,'@x\n'-f,'\tx\n'-f,\"'\rx\"\n'-f,a=b\n'-f,' \
             =c\n"
        );
        assert!(named(&results, &context(None)).starts_with("=n\n=1\n"));
    }

    #[test]
    fn test_formulas_are_prefixed_wherever_a_cell_may_start() {
        for (value, safe) in [
            ("\n=1", "'\n'=1"),
            ("\u{ff1d}1", "'\u{ff1d}1"),
            ("\u{ff0b}1", "'\u{ff0b}1"),
            ("\u{ff0d}1", "'\u{ff0d}1"),
            ("\u{ff20}x", "'\u{ff20}x"),
            ("x;=cmd", "x;'=cmd"),
            ("x;\t=cmd;y;-1", "x;'\t=cmd;y;'-1"),
            ("a\r\n+1", "a\r\n'+1"),
            ("a\r\nb; c", "a\r\nb; c"),
            ("x;\"=1+1;", "x;'\"=1+1;"),
            ("\"=1", "'\"=1"),
            ("x\n\"\"+1", "x\n'\"\"+1"),
            ("x; =1", "x;' =1"),
            ("x;\"\u{a0}\"-1", "x;'\"\u{a0}\"-1"),
            ("\u{feff}@x;\0=1", "'\u{feff}@x;'\0=1"),
            ("\"\tx", "'\"\tx"),
            ("say \"a=b\"; \"c\"", "say \"a=b\"; \"c\""),
            ("", ""),
        ] {
            assert_eq!(neutralize(value), safe, "{value:?}");
        }
    }

    #[test]
    fn test_a_quote_does_not_hide_a_sign_from_a_reader_that_splits_at_semicolons() {
        let results = [("t".into(), texts(&["x;\"=1+1;"]))];
        let escaping = CsvOutput { formulas: Formulas::Escape };
        let mut buf = Vec::new();

        escaping.format_named(&mut buf, &columns(&results), &context(None)).unwrap();

        assert_eq!(String::from_utf8(buf).unwrap(), "t\n\"x;'\"\"=1+1;\"\n");
    }

    #[test]
    fn test_later_documents_have_no_header() {
        let results = [("t".into(), texts(&["x"]))];
        let later = OutputContext { first_document: false, ..context(Some("b.html")) };

        assert_eq!(named(&results, &later), "b.html,x\n");
        assert_eq!(single(&texts(&["x"]), &later), "b.html,x\n");
    }
}
