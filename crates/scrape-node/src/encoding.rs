//! Byte input: the decoding hints and the report of the encoding that was used.

use napi_derive::napi;
use scrape_core::EncodingSource;

/// Hints for `Soup.fromBytes`. A label that names no encoding is ignored.
#[napi(object)]
#[derive(Debug, Clone, Default)]
pub struct DecodeOptions {
    /// Label from the transport, such as the charset of a `Content-Type` header. It wins over a
    /// `meta` declaration and loses to a byte order mark.
    pub encoding: Option<String>,

    /// Encoding used when nothing declares one. Default: UTF-8 if the input is valid UTF-8,
    /// windows-1252 otherwise
    pub fallback: Option<String>,
}

impl DecodeOptions {
    /// The core form of the hints.
    pub fn to_core(&self) -> scrape_core::DecodeOptions<'_> {
        let mut decode = scrape_core::DecodeOptions::new();
        if let Some(label) = &self.encoding {
            decode = decode.label(label);
        }
        if let Some(fallback) = &self.fallback {
            decode = decode.fallback(fallback);
        }
        decode
    }
}

/// How a document given as bytes was decoded.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct EncodingReport {
    /// Name of the encoding in the WHATWG Encoding Standard, such as `windows-1251`.
    pub name: String,

    /// The rule that chose the encoding.
    #[napi(ts_type = "'bom' | 'caller' | 'meta' | 'fallback'")]
    pub source: String,

    /// Whether malformed input was replaced with U+FFFD.
    pub had_replacements: bool,
}

impl From<scrape_core::EncodingReport> for EncodingReport {
    fn from(report: scrape_core::EncodingReport) -> Self {
        let source = match report.source {
            EncodingSource::Bom => "bom",
            EncodingSource::Caller => "caller",
            EncodingSource::Meta => "meta",
            EncodingSource::Fallback => "fallback",
        };
        Self {
            name: report.name.to_owned(),
            source: source.to_owned(),
            had_replacements: report.had_replacements,
        }
    }
}
