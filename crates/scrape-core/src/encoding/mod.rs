//! Byte input: choosing the encoding of a document and decoding it.
//!
//! The order is the one of the HTML standard: byte order mark, label from the caller, `meta`
//! declaration, fallback. Labels and decoders are those of the WHATWG Encoding Standard, from
//! `encoding_rs`. Parsing then works on the decoded text, see
//! [`Soup::parse_bytes`](crate::Soup::parse_bytes).

mod prescan;

use std::borrow::Cow;

use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};

/// Hints for decoding bytes, passed to [`Soup::parse_bytes`](crate::Soup::parse_bytes).
///
/// A label that names no encoding is ignored.
///
/// # Examples
///
/// ```
/// use scrape_core::{DecodeOptions, EncodingSource, Soup, SoupConfig};
///
/// // The charset of a `Content-Type` header.
/// let options = DecodeOptions::new().label("windows-1251");
/// let (soup, report) = Soup::parse_bytes(b"<p>\xcf", &options, SoupConfig::default())?;
///
/// assert_eq!(soup.text(), "\u{41f}");
/// assert_eq!(report.source, EncodingSource::Caller);
/// # Ok::<(), scrape_core::Error>(())
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecodeOptions<'a> {
    label: Option<&'a str>,
    fallback: Option<&'a str>,
}

impl<'a> DecodeOptions<'a> {
    /// Creates options with no label and the default fallback.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the label of the transport, such as the charset of an HTTP `Content-Type` header.
    /// It wins over a `meta` declaration and loses to a byte order mark.
    #[must_use]
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    /// Sets the encoding used when nothing declares one. Without it, the input is read as UTF-8
    /// if it is valid UTF-8 and as windows-1252 otherwise.
    #[must_use]
    pub fn fallback(mut self, fallback: &'a str) -> Self {
        self.fallback = Some(fallback);
        self
    }
}

/// Which rule chose the encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EncodingSource {
    /// A byte order mark.
    Bom,
    /// The label given by the caller.
    Caller,
    /// A `meta` element in the first 1024 bytes.
    Meta,
    /// Nothing declared an encoding.
    Fallback,
}

/// How a document was decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct EncodingReport {
    /// Name of the encoding in the WHATWG Encoding Standard, such as `windows-1251`.
    pub name: &'static str,
    /// The rule that chose the encoding.
    pub source: EncodingSource,
    /// Whether malformed input was replaced with U+FFFD.
    pub had_replacements: bool,
}

/// Decodes `bytes` without a copy when they are already valid UTF-8. A byte order mark is not
/// part of the text.
pub fn decode<'a>(bytes: &'a [u8], options: &DecodeOptions<'_>) -> (Cow<'a, str>, EncodingReport) {
    let labelled = |label: Option<&str>| label.and_then(|l| Encoding::for_label(l.as_bytes()));

    let (encoding, source, body) = if let Some((encoding, length)) = Encoding::for_bom(bytes) {
        (encoding, EncodingSource::Bom, &bytes[length..])
    } else if let Some(encoding) = labelled(options.label) {
        (encoding, EncodingSource::Caller, bytes)
    } else if let Some(encoding) = prescan::meta_encoding(bytes) {
        (encoding, EncodingSource::Meta, bytes)
    } else {
        let encoding = labelled(options.fallback).unwrap_or_else(|| {
            if std::str::from_utf8(bytes).is_ok() { UTF_8 } else { WINDOWS_1252 }
        });
        (encoding, EncodingSource::Fallback, bytes)
    };

    let (text, had_replacements) = encoding.decode_without_bom_handling(body);
    (text, EncodingReport { name: encoding.name(), source, had_replacements })
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    fn decoded(bytes: &[u8], options: &DecodeOptions<'_>) -> (String, &'static str, bool) {
        let (text, report) = decode(bytes, options);
        (text.into_owned(), report.name, report.had_replacements)
    }

    #[test]
    fn test_valid_utf8_is_not_copied() {
        let (text, _) = decode(b"<p>x</p>", &DecodeOptions::new());

        assert_matches!(text, Cow::Borrowed(_));
    }

    #[test]
    fn test_unknown_labels_are_ignored() {
        let options = DecodeOptions::new().label("nope").fallback("also-nope");

        assert_eq!(decoded(b"caf\xe9", &options), ("caf\u{e9}".into(), "windows-1252", false));
    }

    #[test]
    fn test_fallback_replaces_the_default_rule() {
        let options = DecodeOptions::new().fallback("koi8-r");

        assert_eq!(decoded(b"\xc1", &options), ("\u{430}".into(), "KOI8-R", false));
    }

    #[test]
    fn test_replacement_encoding_yields_one_replacement_character() {
        let options = DecodeOptions::new().label("iso-2022-kr");

        assert_eq!(decoded(b"<p>x</p>", &options), ("\u{fffd}".into(), "replacement", true));
    }

    #[test]
    fn test_empty_input_reports_the_fallback() {
        let (text, report) = decode(b"", &DecodeOptions::new());

        assert_eq!((&*text, report.name, report.source), ("", "UTF-8", EncodingSource::Fallback));
    }

    #[test]
    fn test_arbitrary_bytes_do_not_panic() {
        let mut state = 0x2545_f491_u32;
        for length in 0..200 {
            let bytes: Vec<u8> = (0..length)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    b"<>=\"'/!- metacharsetcontentutf8\t\xff\xfe\xef\xbb\xbf\0"[state as usize % 38]
                })
                .collect();
            let mut framed = b"<meta ".to_vec();
            framed.extend_from_slice(&bytes);

            let _ = decode(&bytes, &DecodeOptions::new());
            let _ = decode(&framed, &DecodeOptions::new().label("utf-16le"));
            let _ = decode(&framed, &DecodeOptions::new());
        }
    }
}
