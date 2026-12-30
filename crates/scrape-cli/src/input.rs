//! Reading an input and turning its bytes into a document.

use std::{fs, io, path::Path};

#[cfg(feature = "url")]
use encoding_rs::{Encoding, REPLACEMENT, UTF_8};
#[cfg(feature = "url")]
use scrape_core::EncodingSource;
use scrape_core::{DecodeOptions, EncodingReport, ParseError, Soup, SoupConfig};

use crate::failure::Failure;
#[cfg(feature = "url")]
use crate::fetch::Page;

/// The markup language the inputs are written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Markup {
    /// HTML, read as a browser reads it.
    Html,
    /// XML, with names kept as written.
    Xml,
}

impl Markup {
    /// The name the language goes by in messages.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Html => "HTML",
            Self::Xml => "XML",
        }
    }

    /// Parses `text` with the default limits.
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError`] if the document exceeds the parser limits.
    pub fn parse(self, text: &str) -> Result<Soup, ParseError> {
        match self {
            Self::Html => Soup::parse_with_config(text, SoupConfig::default()),
            Self::Xml => Soup::parse_xml(text, SoupConfig::default()),
        }
    }

    /// Decodes and parses a fetched page. `label` is the one of `--encoding`.
    ///
    /// A byte order mark decides, then a known `label`, then the header charset. HTML goes on to
    /// `meta`, UTF-8 if valid and windows-1252, while XML is otherwise UTF-8.
    ///
    /// # Errors
    ///
    /// Returns a [`PageError`] if the header charset cannot be honored, the XML is malformed in
    /// its encoding, or the document exceeds the parser limits.
    #[cfg(feature = "url")]
    pub fn parse_page(self, page: &Page, label: Option<&str>) -> Result<Soup, PageError> {
        let charset = page.charset.as_deref().and_then(HeaderCharset::of);
        let has_bom = Encoding::for_bom(&page.body).is_some();
        let label = label.filter(|label| Encoding::for_label(label.as_bytes()).is_some());

        // The server named an encoding no decoder reads, and its 7-bit bytes would pass as UTF-8.
        if !has_bom
            && label.is_none()
            && let Some(HeaderCharset::Replacement(name)) = charset
        {
            return Err(PageError::UnsupportedCharset(name.to_string()));
        }

        match self {
            Self::Html => parse_html_page(&page.body, label, charset),
            Self::Xml => {
                let declared = match charset {
                    Some(HeaderCharset::Known(encoding)) => encoding,
                    _ => UTF_8,
                };
                // `decode` lets a byte order mark win over `declared`.
                let (text, used, malformed) = declared.decode(&page.body);
                if malformed {
                    return Err(match charset {
                        Some(HeaderCharset::Unknown(name)) if !has_bom => {
                            PageError::UnsupportedCharset(name.to_string())
                        }
                        _ => PageError::Malformed(used.name()),
                    });
                }
                Ok(self.parse(&text)?)
            }
        }
    }
}

/// The charset a `Content-Type` header names.
#[cfg(feature = "url")]
#[derive(Debug, Clone, Copy)]
enum HeaderCharset<'a> {
    /// A label of an encoding that can be decoded.
    Known(&'static Encoding),
    /// A label the Encoding Standard maps to its `replacement` encoding.
    Replacement(&'a str),
    /// A label the Encoding Standard does not know.
    Unknown(&'a str),
}

#[cfg(feature = "url")]
impl<'a> HeaderCharset<'a> {
    /// `None` for a blank value, which counts as no charset.
    fn of(value: &'a str) -> Option<Self> {
        let label = value.trim();
        if label.is_empty() {
            return None;
        }
        Some(match Encoding::for_label(label.as_bytes()) {
            Some(encoding) if encoding == REPLACEMENT => Self::Replacement(label),
            Some(encoding) => Self::Known(encoding),
            None => Self::Unknown(label),
        })
    }
}

/// Why a fetched page is no document.
#[cfg(feature = "url")]
#[derive(Debug, thiserror::Error)]
pub enum PageError {
    /// The header charset names no encoding that can decode the page.
    // The server controls the label, so only its start is printed.
    #[error("unsupported charset in the Content-Type header: {0:.40}")]
    UnsupportedCharset(String),
    /// XML with bytes that are invalid in the named encoding.
    #[error("the page is not valid {0}")]
    Malformed(&'static str),
    /// The decoded text exceeds the parser limits.
    #[error(transparent)]
    Parse(#[from] ParseError),
}

#[cfg(feature = "url")]
impl From<PageError> for Failure {
    fn from(error: PageError) -> Self {
        match error {
            PageError::Parse(error) => Self::parse(error),
            other => Self::input(other),
        }
    }
}

#[cfg(feature = "url")]
fn parse_html_page(
    body: &[u8],
    label: Option<&str>,
    charset: Option<HeaderCharset<'_>>,
) -> Result<Soup, PageError> {
    let label = label.or_else(|| match charset {
        Some(HeaderCharset::Known(encoding)) => Some(encoding.name()),
        _ => None,
    });
    let (soup, report) = Soup::parse_bytes(body, &decode_options(label), SoupConfig::default())?;

    // An unknown label over valid UTF-8 is common and harmless; over anything else it is a guess.
    if let Some(HeaderCharset::Unknown(name)) = charset
        && report.source == EncodingSource::Fallback
        && report.name != UTF_8.name()
    {
        return Err(PageError::UnsupportedCharset(name.to_string()));
    }
    // Never the URL, which may carry secrets.
    log_encoding("<url>", report);
    Ok(soup)
}

/// The hints for decoding bytes under a label, if there is one.
pub fn decode_options(label: Option<&str>) -> DecodeOptions<'_> {
    label.map_or_else(DecodeOptions::new, |label| DecodeOptions::new().label(label))
}

/// Logs how `input` was decoded. Standard output never carries the encoding.
pub fn log_encoding(input: &str, report: EncodingReport) {
    tracing::debug!(
        file = input,
        encoding = report.name,
        source = ?report.source,
        had_replacements = report.had_replacements,
        "decoded input"
    );
}

/// How the bytes of a file or of stdin become a document.
#[derive(Debug, Clone, Copy)]
pub enum Decoding<'a> {
    /// The input has to be UTF-8.
    Utf8(Markup),
    /// HTML, in the encoding chosen from the bytes and these hints, as a browser does.
    Detect(DecodeOptions<'a>),
}

/// The document of one input.
#[derive(Debug)]
pub struct Input {
    /// The parsed document.
    pub soup: Soup,
    /// How the input was decoded, if its encoding was detected.
    pub encoding: Option<EncodingReport>,
}

impl Decoding<'_> {
    /// Reads, decodes and parses the file at `path`.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Input`] if the file cannot be read or is not UTF-8 without detection,
    /// and [`Failure::Limit`] if it exceeds the parser limits.
    pub fn read_file(self, path: &Path) -> Result<Input, Failure> {
        match self {
            Self::Utf8(markup) => {
                parse_text(markup, &fs::read_to_string(path).map_err(Failure::input)?)
            }
            Self::Detect(options) => {
                parse_bytes(&fs::read(path).map_err(Failure::input)?, &options)
            }
        }
    }

    /// Reads `input` to its end, decodes and parses it.
    ///
    /// # Errors
    ///
    /// Same as [`read_file`](Self::read_file).
    pub fn read(self, mut input: impl io::Read) -> Result<Input, Failure> {
        match self {
            Self::Utf8(markup) => {
                let mut text = String::new();
                input.read_to_string(&mut text).map_err(Failure::input)?;
                parse_text(markup, &text)
            }
            Self::Detect(options) => {
                let mut bytes = Vec::new();
                input.read_to_end(&mut bytes).map_err(Failure::input)?;
                parse_bytes(&bytes, &options)
            }
        }
    }
}

fn parse_text(markup: Markup, text: &str) -> Result<Input, Failure> {
    let soup = markup.parse(text).map_err(Failure::parse)?;
    Ok(Input { soup, encoding: None })
}

fn parse_bytes(bytes: &[u8], options: &DecodeOptions<'_>) -> Result<Input, Failure> {
    let (soup, report) =
        Soup::parse_bytes(bytes, options, SoupConfig::default()).map_err(Failure::parse)?;
    Ok(Input { soup, encoding: Some(report) })
}

#[cfg(all(test, feature = "url"))]
mod tests {
    use super::*;

    #[test]
    fn test_unsupported_charset_message_cuts_the_label() {
        let page = Page {
            body: b"caf\xe9".to_vec(),
            charset: Some("x".repeat(100)),
            address: ureq::http::Uri::from_static("http://h/"),
        };

        let Err(error) = Markup::Html.parse_page(&page, None) else {
            panic!("an unknown charset over bytes that are not UTF-8 is an error");
        };

        assert_eq!(
            error.to_string(),
            format!("unsupported charset in the Content-Type header: {}", "x".repeat(40))
        );
    }
}
