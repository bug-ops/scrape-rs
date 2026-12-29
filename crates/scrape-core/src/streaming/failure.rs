//! The cause of a failed streaming operation.

use lol_html::errors::{AttributeNameError, RewritingError, SelectorError};

/// Failure inside the streaming parser: a rejected selector, a rejected attribute name, or a
/// rewriter that could not go on.
///
/// It is the source of [`Error::Streaming`](crate::Error::Streaming), and its own
/// [`source`](std::error::Error::source) is the underlying cause. The cause comes from a
/// dependency, so its type is not part of this API.
///
/// # Examples
///
/// ```
/// use std::error::Error as _;
///
/// use scrape_core::{Error, StreamingSoup};
///
/// let mut streaming = StreamingSoup::new();
/// let Err(error) = streaming.on_element("div[", |_| Ok(())) else { panic!("rejected") };
///
/// assert!(matches!(error, Error::Streaming(_)));
/// assert!(error.source().and_then(|failure| failure.source()).is_some());
/// ```
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct StreamingFailure(Kind);

#[derive(Debug, thiserror::Error)]
enum Kind {
    #[error("invalid streaming selector {selector:?}")]
    Selector {
        selector: String,
        #[source]
        source: SelectorError,
    },
    #[error("invalid attribute name")]
    AttributeName(#[source] AttributeNameError),
    #[error("rewriting failed")]
    Rewriting(#[source] RewritingError),
}

impl StreamingFailure {
    pub(crate) fn selector(selector: &str, source: SelectorError) -> Self {
        Self(Kind::Selector { selector: selector.to_owned(), source })
    }

    pub(crate) fn attribute_name(source: AttributeNameError) -> Self {
        Self(Kind::AttributeName(source))
    }

    pub(crate) fn rewriting(source: RewritingError) -> Self {
        Self(Kind::Rewriting(source))
    }
}
