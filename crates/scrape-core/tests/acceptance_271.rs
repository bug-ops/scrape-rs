//! Acceptance tests for #271: configured parsing reports depth and strict-mode errors.

use std::assert_matches;

use scrape_core::{ParseError, Soup, SoupConfig};

/// Foster-parented chain: the nested divs are inserted before the table, not appended.
fn fostered(depth: usize) -> String {
    format!("<table>{}", "<div>".repeat(depth))
}

fn config(max_depth: usize, strict: bool) -> SoupConfig {
    SoupConfig::builder().max_depth(max_depth).strict_mode(strict).build()
}

#[test]
fn test_parse_with_config_depth_exceeded_is_an_error_in_both_modes() {
    for strict in [false, true] {
        let result =
            Soup::parse_with_config("<div><div><div>x</div></div></div>", config(2, strict));
        assert_matches!(
            result,
            Err(ParseError::MaxDepthExceeded { max_depth: 2, .. }),
            "strict={strict}: {result:?}"
        );
    }
}

#[test]
fn test_parse_with_config_foster_parented_depth_is_enforced() {
    let result = Soup::parse_with_config(&fostered(10), config(6, false));

    assert_matches!(result, Err(ParseError::MaxDepthExceeded { max_depth: 6, .. }), "{result:?}");
}

#[test]
fn test_parse_fragment_with_config_depth_exceeded_is_an_error() {
    let html = "<div>".repeat(10);

    let result = Soup::parse_fragment_with_config(&html, "body", config(3, false));

    assert_matches!(result, Err(ParseError::MaxDepthExceeded { max_depth: 3, .. }), "{result:?}");
}

#[test]
fn test_parse_with_config_strict_stray_end_tag_is_malformed() {
    let html = "<!DOCTYPE html><html><body></span></body></html>";

    let strict = Soup::parse_with_config(html, config(512, true));
    assert_matches!(strict, Err(ParseError::MalformedHtml { .. }), "{strict:?}");
    assert!(Soup::parse_with_config(html, config(512, false)).is_ok());
}

#[test]
fn test_parse_with_config_strict_accepts_well_formed_document() {
    let html = "<!DOCTYPE html><html><head><title>t</title></head><body><p>x</p></body></html>";

    let soup = Soup::parse_with_config(html, config(512, true)).unwrap();

    assert_eq!(soup.title().as_deref(), Some("t"));
}

#[test]
fn test_parse_with_config_blank_input_is_an_empty_document() {
    for html in ["", "  \n\t "] {
        let soup = Soup::parse_with_config(html, config(512, true)).unwrap();
        assert!(soup.find("p").unwrap().is_none());
    }
}

#[cfg(feature = "parallel")]
#[test]
fn test_parse_batch_with_config_reports_each_document_in_order() {
    let deep = "<div>".repeat(10);
    let documents = ["<p>a</p>", deep.as_str(), "<p>c</p>"];

    let results = scrape_core::parallel::parse_batch_with_config(&documents, &config(5, false));

    assert_eq!(results.len(), 3);
    assert!(results[0].is_ok());
    assert_matches!(results[1], Err(ParseError::MaxDepthExceeded { .. }));
    assert!(results[2].is_ok());
}
