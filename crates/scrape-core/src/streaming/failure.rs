//! The cause of a failed streaming operation.

use lol_html::errors::{AttributeNameError, RewritingError, SelectorError};

use crate::query::QueryError;

/// Failure inside the streaming parser: a rejected selector, a rejected attribute name, an
/// encoding it cannot read, or a rewriter that could not go on.
///
/// It is the source of [`Error::Streaming`](crate::Error::Streaming), and its own
/// [`source`](std::error::Error::source) is the underlying cause. The cause comes from a
/// dependency, so its type is not part of this API.
///
/// # Examples
///
/// ```
/// use std::{assert_matches, error::Error as _};
///
/// use scrape_core::{Error, StreamingSoup};
///
/// let mut streaming = StreamingSoup::new();
/// let Err(error) = streaming.on_element("div[", |_| Ok(())) else { panic!("rejected") };
///
/// assert_matches!(error, Error::Streaming(_));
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
    #[error("invalid streaming selector {selector:?}")]
    InvalidSelector {
        selector: String,
        #[source]
        source: QueryError,
    },
    #[error("streaming selector {0:?} depends on other elements of the document")]
    TreeDependentSelector(String),
    #[error("invalid attribute name")]
    AttributeName(#[source] AttributeNameError),
    #[error("rewriting failed")]
    Rewriting(#[source] RewritingError),
    #[error("the streaming parser cannot read {0}, which is not ASCII-compatible")]
    Encoding(&'static str),
}

impl StreamingFailure {
    pub(crate) fn selector(selector: &str, source: SelectorError) -> Self {
        Self(Kind::Selector { selector: selector.to_owned(), source })
    }

    pub(super) fn invalid_selector(selector: &str, source: QueryError) -> Self {
        Self(Kind::InvalidSelector { selector: selector.to_owned(), source })
    }

    pub(super) fn tree_dependent_selector(selector: &str) -> Self {
        Self(Kind::TreeDependentSelector(selector.to_owned()))
    }

    pub(crate) fn attribute_name(source: AttributeNameError) -> Self {
        Self(Kind::AttributeName(source))
    }

    pub(crate) fn rewriting(source: RewritingError) -> Self {
        Self(Kind::Rewriting(source))
    }

    pub(super) fn encoding(name: &'static str) -> Self {
        Self(Kind::Encoding(name))
    }
}
