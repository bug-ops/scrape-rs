//! Parser error types.

use thiserror::Error;

/// Result type for parser operations.
pub type ParseResult<T> = Result<T, ParseError>;

/// Errors that can occur while parsing HTML or XML.
///
/// # Examples
///
/// ```
/// use scrape_core::{Soup, SoupConfig};
///
/// let config = SoupConfig::builder().strict_mode(true).build();
/// let error = Soup::parse_with_config("<!DOCTYPE html>\n</span>", config).unwrap_err();
///
/// assert_eq!(error.line(), Some(2));
/// ```
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ParseError {
    /// Document exceeds maximum nesting depth.
    #[error("maximum nesting depth of {max_depth} exceeded at line {line}")]
    MaxDepthExceeded {
        /// Configured maximum depth.
        max_depth: usize,
        /// Source line at which the depth was first exceeded, counted from 1.
        line: usize,
    },

    /// A tag has more attributes than
    /// [`SoupConfig::max_attributes`](crate::SoupConfig::max_attributes).
    #[error("more than {max_attributes} attributes on a tag at line {line}")]
    TooManyAttributes {
        /// Configured limit on attributes per tag.
        max_attributes: usize,
        /// Source line at which the limit was passed, counted from 1.
        line: usize,
    },

    /// The HTML parser had to create more nodes than the input accounts for, beyond
    /// [`SoupConfig::max_extra_nodes`](crate::SoupConfig::max_extra_nodes).
    #[error("more than {max_extra_nodes} extra nodes created at line {line}")]
    TooManyNodes {
        /// Configured limit on extra nodes.
        max_extra_nodes: usize,
        /// Source line at which the limit was passed, counted from 1.
        line: usize,
    },

    /// Input is empty or contains only whitespace.
    #[error("empty or whitespace-only input")]
    EmptyInput,

    /// Malformed HTML construct.
    #[error("malformed HTML: {message} at line {line}")]
    MalformedHtml {
        /// Description of the malformation.
        message: String,
        /// Source line at which the first error was reported, counted from 1.
        line: usize,
    },

    /// Malformed XML, reported by [`Soup::parse_xml`](crate::Soup) in strict mode.
    #[error("malformed XML: {message} at line {line}")]
    MalformedXml {
        /// Description of the malformation.
        message: String,
        /// Source line of the error, counted from 1.
        line: usize,
    },

    /// Internal parser error.
    #[error("internal parser error: {0}")]
    InternalError(String),
}

impl ParseError {
    /// Returns the source line of the error, counted from 1, if the error has one.
    ///
    /// Lines of a fragment are counted from its start.
    #[must_use]
    pub fn line(&self) -> Option<usize> {
        match self {
            Self::MaxDepthExceeded { line, .. }
            | Self::TooManyAttributes { line, .. }
            | Self::TooManyNodes { line, .. }
            | Self::MalformedHtml { line, .. }
            | Self::MalformedXml { line, .. } => Some(*line),
            Self::EmptyInput | Self::InternalError(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_messages_name_the_line() {
        let depth = ParseError::MaxDepthExceeded { max_depth: 512, line: 10 };
        let malformed = ParseError::MalformedHtml { message: "unclosed tag".into(), line: 2 };

        assert_eq!(depth.to_string(), "maximum nesting depth of 512 exceeded at line 10");
        assert_eq!(malformed.to_string(), "malformed HTML: unclosed tag at line 2");
        assert_eq!((depth.line(), malformed.line()), (Some(10), Some(2)));
    }

    #[test]
    fn test_messages_of_parse_limits() {
        let attributes = ParseError::TooManyAttributes { max_attributes: 4, line: 3 };
        let nodes = ParseError::TooManyNodes { max_extra_nodes: 5, line: 6 };

        assert_eq!(attributes.to_string(), "more than 4 attributes on a tag at line 3");
        assert_eq!(nodes.to_string(), "more than 5 extra nodes created at line 6");
        assert_eq!((attributes.line(), nodes.line()), (Some(3), Some(6)));
    }

    #[test]
    fn test_errors_without_a_line() {
        let internal = ParseError::InternalError("unexpected state".into());

        assert_eq!(ParseError::EmptyInput.to_string(), "empty or whitespace-only input");
        assert_eq!(internal.to_string(), "internal parser error: unexpected state");
        assert_eq!((ParseError::EmptyInput.line(), internal.line()), (None, None));
    }
}
