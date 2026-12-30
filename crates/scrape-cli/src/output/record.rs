//! Writing the records of `--each`.

use std::io::{self, Write};

use serde::{Serialize, Serializer};

use super::{
    OutputContext,
    csv::{Formulas, write_cells, write_row},
    json::write_line,
};

/// The formats that can hold a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordFormat {
    /// One object per line.
    Json {
        /// Whether to indent it.
        pretty: bool,
    },
    /// One row per record under a header of field names.
    Csv(Formulas),
}

impl RecordFormat {
    /// Writes what precedes the first record of a run.
    ///
    /// # Errors
    ///
    /// Returns an IO error if writing fails.
    pub fn write_header(
        self,
        writer: &mut dyn Write,
        names: &[&str],
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        match self {
            Self::Json { .. } => Ok(()),
            Self::Csv(formulas) => write_cells(writer, formulas, names, context),
        }
    }

    /// Writes the records of one document. `rows` holds the values in the order of `names`, and is
    /// read one record at a time.
    ///
    /// # Errors
    ///
    /// Returns an IO error if writing fails.
    pub fn write(
        self,
        writer: &mut dyn Write,
        names: &[&str],
        rows: impl Iterator<Item = Vec<Option<String>>>,
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        match self {
            Self::Json { pretty } => {
                for values in rows {
                    let record = Record { names, values: &values };
                    match context.filename {
                        Some(file) => {
                            let document = FileRecord { file, record };
                            write_line(writer, &document, pretty, context.controls)?;
                        }
                        None => write_line(writer, &record, pretty, context.controls)?,
                    }
                }
                Ok(())
            }
            Self::Csv(formulas) => {
                let mut wtr = csv::Writer::from_writer(writer);
                for values in rows {
                    let cells = values.iter().map(|value| value.as_deref().unwrap_or_default());
                    write_row(&mut wtr, formulas, context, cells)?;
                }
                wtr.flush()
            }
        }
    }
}

/// The fields of one record as a map in the order of the command line.
struct Record<'a> {
    names: &'a [&'a str],
    values: &'a [Option<String>],
}

impl Serialize for Record<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.names.iter().zip(self.values))
    }
}

#[derive(Serialize)]
struct FileRecord<'a> {
    file: &'a str,
    record: Record<'a>,
}

#[cfg(test)]
mod tests {
    use super::{super::fixtures::context, *};

    fn written(format: RecordFormat, filename: Option<&str>) -> String {
        let names = ["b", "a"];
        let rows = [vec![Some("1\n2".into()), None]];
        let mut buf = Vec::new();
        format.write_header(&mut buf, &names, &context(filename)).unwrap();
        format.write(&mut buf, &names, rows.into_iter(), &context(filename)).unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn test_a_record_is_an_object_in_field_order() {
        let json = RecordFormat::Json { pretty: false };

        assert_eq!(written(json, None), "{\"b\":\"1\\n2\",\"a\":null}\n");
        assert_eq!(
            written(json, Some("f")),
            "{\"file\":\"f\",\"record\":{\"b\":\"1\\n2\",\"a\":null}}\n"
        );
    }

    #[test]
    fn test_a_record_is_a_csv_row_with_empty_cells_for_missing_fields() {
        let csv = RecordFormat::Csv(Formulas::Keep);

        assert_eq!(written(csv, None), "b,a\n\"1\n2\",\n");
        assert_eq!(written(csv, Some("f")), "file,b,a\nf,\"1\n2\",\n");
    }
}
