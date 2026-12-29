//! Acceptance tests for #273: parse errors are a typed, chained source.

use std::{assert_matches, error::Error as _};

use scrape_core::{Error, ParseError};

#[test]
fn test_error_from_parse_error_keeps_the_source() {
    let error = Error::from(ParseError::EmptyInput);

    assert_eq!(error.to_string(), "failed to parse HTML");
    assert_matches!(error, Error::Parse(ParseError::EmptyInput));
    let source = error.source().and_then(|s| s.downcast_ref::<ParseError>());
    assert_matches!(source, Some(ParseError::EmptyInput), "{source:?}");
}
