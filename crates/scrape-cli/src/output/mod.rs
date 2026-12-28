//! Output formatting for extraction results.

mod csv;
mod html;
mod json;
mod pipe;
mod text;

use std::io::{self, Write};

pub use self::{
    csv::CsvOutput, html::HtmlOutput, json::JsonOutput, pipe::PipeWriter, text::TextOutput,
};
use crate::extract::{Extraction, Matches};

/// Where one document of results stands in the output of a run.
#[derive(Debug, Clone, Copy)]
pub struct OutputContext<'a> {
    /// The input file, if its name is to be shown.
    pub filename: Option<&'a str>,
    /// The byte that ends each record of text and HTML output.
    pub delimiter: u8,
    /// Whether nothing was written before, so that headers belong here.
    pub first_document: bool,
}

/// Trait for output formatters.
///
/// Uses `&mut dyn Write` instead of generics to allow dynamic dispatch.
pub trait Output {
    /// Format single selector results.
    ///
    /// # Errors
    ///
    /// Returns an IO error if writing fails.
    fn format_single(
        &self,
        writer: &mut dyn Write,
        results: &[Extraction],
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
        results: &[(String, Vec<Extraction>)],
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
        matches: &Matches,
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        match matches {
            Matches::Single(results) => self.format_single(writer, results, context),
            Matches::Named(results) => self.format_named(writer, results, context),
        }
    }
}

/// Contexts and results the formatter tests share.
#[cfg(test)]
mod fixtures {
    use super::{Extraction, OutputContext};

    /// The first document of a run, newline delimited.
    pub const fn context(filename: Option<&str>) -> OutputContext<'_> {
        OutputContext { filename, delimiter: b'\n', first_document: true }
    }

    pub fn texts(values: &[&str]) -> Vec<Extraction> {
        values
            .iter()
            .map(|value| Extraction { attrs: None, html: None, text: Some((*value).into()) })
            .collect()
    }

    pub fn missing() -> Extraction {
        Extraction { attrs: None, html: None, text: None }
    }
}
