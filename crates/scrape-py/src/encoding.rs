//! The report of the encoding that decoded byte input.

use pyo3::prelude::*;
use scrape_core::{DecodeOptions, EncodingReport, EncodingSource};

/// The decoding hints of the byte input functions.
pub fn decode_options<'a>(
    encoding: Option<&'a str>,
    fallback: Option<&'a str>,
) -> DecodeOptions<'a> {
    let mut options = DecodeOptions::new();
    if let Some(label) = encoding {
        options = options.label(label);
    }
    if let Some(fallback) = fallback {
        options = options.fallback(fallback);
    }
    options
}

/// How a document given as bytes was decoded.
///
/// Example:
///     >>> report = Soup.from_bytes(b"<p>x</p>").encoding
///     >>> report.name, report.source, report.had_replacements
///     ('UTF-8', 'fallback', False)
#[pyclass(name = "EncodingReport", frozen)]
pub struct PyEncodingReport(pub EncodingReport);

#[pymethods]
impl PyEncodingReport {
    /// Name of the encoding in the WHATWG Encoding Standard, such as "windows-1251".
    #[getter]
    fn name(&self) -> &'static str {
        self.0.name
    }

    /// The rule that chose the encoding: "bom", "caller", "meta" or "fallback".
    #[getter]
    fn source(&self) -> &'static str {
        match self.0.source {
            EncodingSource::Bom => "bom",
            EncodingSource::Caller => "caller",
            EncodingSource::Meta => "meta",
            EncodingSource::Fallback => "fallback",
        }
    }

    /// Whether malformed input was replaced with U+FFFD.
    #[getter]
    fn had_replacements(&self) -> bool {
        self.0.had_replacements
    }

    fn __repr__(&self) -> String {
        format!(
            "EncodingReport(name='{}', source='{}', had_replacements={})",
            self.name(),
            self.source(),
            if self.0.had_replacements { "True" } else { "False" }
        )
    }
}
