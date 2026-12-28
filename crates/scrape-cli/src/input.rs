//! Reading an input and turning its bytes into a document.

use std::{fs, io, path::Path};

use anyhow::Result;
use scrape_core::{DecodeOptions, EncodingReport, Soup, SoupConfig};

use crate::extract::{Extractor, Matches};

/// How the bytes of a file or of stdin become text.
#[derive(Debug, Clone, Copy)]
pub enum Decoding<'a> {
    /// The input has to be UTF-8.
    Utf8,
    /// The encoding is chosen from the bytes and these hints, as a browser does.
    Detect(DecodeOptions<'a>),
}

/// What was taken from one input.
#[derive(Debug)]
pub struct Extracted {
    /// What the query found.
    pub matches: Matches,
    /// How the input was decoded, if its encoding was detected.
    pub encoding: Option<EncodingReport>,
}

impl Extracted {
    /// Logs how `input` was decoded. Standard output never carries the encoding.
    pub fn log_encoding(&self, input: &str) {
        if let Some(report) = self.encoding {
            tracing::debug!(
                file = input,
                encoding = report.name,
                source = ?report.source,
                had_replacements = report.had_replacements,
                "decoded input"
            );
        }
    }
}

impl Decoding<'_> {
    /// Reads, decodes and queries the file at `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read, is not UTF-8 without detection, or exceeds
    /// the parser limits.
    pub fn extract_file(self, extractor: &Extractor<'_>, path: &Path) -> Result<Extracted> {
        match self {
            Self::Utf8 => extract_text(extractor, &fs::read_to_string(path)?),
            Self::Detect(options) => extract_bytes(extractor, &fs::read(path)?, &options),
        }
    }

    /// Reads `input` to its end, decodes and queries it.
    ///
    /// # Errors
    ///
    /// Same as [`extract_file`](Self::extract_file).
    pub fn extract_reader(
        self,
        extractor: &Extractor<'_>,
        mut input: impl io::Read,
    ) -> Result<Extracted> {
        match self {
            Self::Utf8 => {
                let mut html = String::new();
                input.read_to_string(&mut html)?;
                extract_text(extractor, &html)
            }
            Self::Detect(options) => {
                let mut bytes = Vec::new();
                input.read_to_end(&mut bytes)?;
                extract_bytes(extractor, &bytes, &options)
            }
        }
    }
}

fn extract_text(extractor: &Extractor<'_>, html: &str) -> Result<Extracted> {
    Ok(Extracted { matches: extractor.extract(html)?, encoding: None })
}

fn extract_bytes(
    extractor: &Extractor<'_>,
    bytes: &[u8],
    options: &DecodeOptions<'_>,
) -> Result<Extracted> {
    let (soup, report) = Soup::parse_bytes(bytes, options, SoupConfig::default())?;
    Ok(Extracted { matches: extractor.query_document(&soup), encoding: Some(report) })
}
