//! What a run does with each document: query it, then write what was found.

use std::io::{self, Write};

use crate::{
    document::Parsed,
    extract::{Extractor, Matches},
    output::{Output, OutputContext},
};

/// The query and the output format of a run.
pub trait Job: Sync {
    /// What the query finds in one document.
    type Found: Send;

    /// Runs the query over a document.
    fn query(&self, page: Parsed) -> Self::Found;

    /// Whether anything was found, which decides the exit code.
    fn found(&self, found: &Self::Found) -> bool;

    /// Writes what precedes the first document of a run, for formats that have a header.
    fn write_header(&self, writer: &mut dyn Write, context: &OutputContext<'_>) -> io::Result<()>;

    /// Writes the results of one document, after the header if the context asks for it.
    fn write(
        &self,
        writer: &mut dyn Write,
        found: &Self::Found,
        context: &OutputContext<'_>,
    ) -> io::Result<()>;
}

/// Matched elements, as a positional selector or `--select` finds them.
pub struct Elements<'a> {
    /// What to select and take from the elements.
    pub extractor: Extractor<'a>,
    /// How to write it.
    pub output: Box<dyn Output>,
}

impl Job for Elements<'_> {
    type Found = Matches;

    fn query(&self, page: Parsed) -> Matches {
        self.extractor.query_document(page)
    }

    fn found(&self, matches: &Matches) -> bool {
        self.extractor.has_value(matches)
    }

    fn write_header(&self, writer: &mut dyn Write, context: &OutputContext<'_>) -> io::Result<()> {
        self.output.write_header(writer, &self.extractor.query.column_names(), context)
    }

    fn write(
        &self,
        writer: &mut dyn Write,
        matches: &Matches,
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        self.output.format(writer, &self.extractor, matches, context)
    }
}
