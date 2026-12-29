//! Acceptance tests for #362: parse errors carry a line number.

use std::assert_matches;

use scrape_core::{ParseError, Soup, SoupConfig};

fn strict() -> SoupConfig {
    SoupConfig::builder().strict_mode(true).build()
}

#[test]
fn test_malformed_html_reports_the_line() {
    let error = Soup::parse_with_config("<!DOCTYPE html>\n<div>\n\n</span></div>", strict())
        .expect_err("malformed");

    assert_eq!(error.line(), Some(4), "{error:?}");
    assert_matches!(error, ParseError::MalformedHtml { line: 4, .. }, "{error:?}");
    assert!(error.to_string().contains("line 4"), "{error}");
}

#[test]
fn test_the_first_error_wins() {
    let error = Soup::parse_with_config("<!DOCTYPE html>\n</span>\n\n</b>", strict())
        .expect_err("malformed");

    assert_eq!(error.line(), Some(2), "{error:?}");
}

#[test]
fn test_max_depth_reports_the_line() {
    let config = SoupConfig::builder().max_depth(3).build();

    let error =
        Soup::parse_with_config("\n\n\n<div><div><div><div><div>", config).expect_err("too deep");

    assert_matches!(error, ParseError::MaxDepthExceeded { line: 4, .. }, "{error:?}");
    assert!(error.to_string().contains("line 4"), "{error}");
}
