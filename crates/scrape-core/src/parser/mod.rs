//! HTML parsing implementations.
//!
//! This module provides different HTML parsing strategies:
//!
//! - **html5ever**: Spec-compliant HTML5 parser for correct parsing of all HTML
//!
//! # Architecture
//!
//! The parser module is responsible for converting raw HTML bytes into a DOM
//! tree structure. It uses the `html5ever` crate for spec-compliant parsing.
//!
//! # Example
//!
//! ```rust,ignore
//! use scrape_core::{Html5everParser, Parser, SoupConfig};
//!
//! let parser = Html5everParser;
//! let config = SoupConfig::default();
//! let document = parser.parse_with_config("<html><body>Hello</body></html>", &config)?;
//! ```

mod error;
mod feed;
pub mod fragment;
mod html5;
#[cfg(test)]
mod limit_tests;
pub mod sink;
#[cfg(test)]
mod tests;
#[cfg(feature = "xml")]
pub mod xml;

pub use error::{ParseError, ParseResult};
pub use html5::Html5everParser;

use crate::{SoupConfig, dom::Document};

/// Tells whether `text` holds only HTML (ASCII) whitespace; U+00A0 and U+3000 are content.
pub fn is_html_whitespace(text: &str) -> bool {
    text.trim_ascii().is_empty()
}

/// Sealed trait module to prevent external implementations.
mod private {
    /// Marker trait for sealing [`Parser`](super::Parser).
    pub trait Sealed {}
}

/// A sealed trait for HTML parsers.
///
/// This trait is sealed and cannot be implemented outside of this crate.
/// Use [`Html5everParser`] for spec-compliant HTML5 parsing.
///
/// # Example
///
/// ```rust,ignore
/// use scrape_core::{Html5everParser, Parser};
///
/// let parser = Html5everParser;
/// let document = parser.parse("<html><body>Hello</body></html>")?;
/// ```
pub trait Parser: private::Sealed {
    /// Parses HTML with default configuration.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError::EmptyInput`] if the input is empty or whitespace-only.
    fn parse(&self, html: &str) -> ParseResult<Document> {
        self.parse_with_config(html, &SoupConfig::default())
    }

    /// Parses HTML with the given configuration.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] if parsing fails:
    /// - [`ParseError::EmptyInput`] if the input is empty or whitespace-only
    /// - [`ParseError::MaxDepthExceeded`] if nesting exceeds `config.max_depth`
    /// - [`ParseError::TooManyAttributes`] if a tag has more than `config.max_attributes`
    /// - [`ParseError::TooManyNodes`] if the tree grows past what the input accounts for by more
    ///   than `config.max_extra_nodes`
    /// - [`ParseError::MalformedHtml`] if `config.strict_mode` is set and the input is malformed
    fn parse_with_config(&self, html: &str, config: &SoupConfig) -> ParseResult<Document>;
}
