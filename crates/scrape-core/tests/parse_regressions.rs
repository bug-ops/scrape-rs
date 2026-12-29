//! Regression tests for tree construction: document root selection and the depth limit.

use std::assert_matches;

use scrape_core::{ParseError, Soup, SoupConfig};

#[test]
fn test_leading_comment_does_not_become_root() {
    let html =
        "<!-- banner --><!DOCTYPE html><html><body><p id=\"a\" class=\"c\">x</p></body></html>";
    let config = SoupConfig::builder().include_comments(true).build();
    let soup = Soup::parse_with_config(html, config).unwrap();

    assert_eq!(soup.root().unwrap().name(), Some("html"));
    assert!(soup.find("#a").unwrap().is_some());
    assert!(soup.find(".c").unwrap().is_some());
    assert!(soup.find("p").unwrap().is_some());
    assert!(soup.to_html().starts_with("<html><!-- banner -->"), "{}", soup.to_html());
}

/// Asserts that `html` parses at exactly `depth` levels and no fewer.
fn assert_depth(html: &str, depth: usize) {
    let parse = |max_depth| {
        Soup::parse_with_config(html, SoupConfig::builder().max_depth(max_depth).build())
    };
    assert!(parse(depth).is_ok(), "{html} at {depth}: {:?}", parse(depth).err());
    assert_matches!(
        parse(depth - 1),
        Err(ParseError::MaxDepthExceeded { .. }),
        "{html} at {}",
        depth - 1
    );
}

#[test]
fn test_max_depth_boundary_for_appended_nodes() {
    // html > body > div > div > text
    assert_depth("<div><div>x</div></div>", 5);
}

#[test]
fn test_max_depth_boundary_for_foster_parented_subtree() {
    // html > body > div > span > b > i > text, moved in front of the table
    assert_depth("<table><div><span><b><i>x", 7);
}

/// Misnested formatting elements make the adoption agency move whole subtrees under detached
/// elements, which only get their real depth once those are attached.
fn adoption_html(outer: usize, rounds: usize, inner: usize) -> String {
    let outer = "<div>".repeat(outer);
    let round = format!("<b>{}</b>", "<div>".repeat(inner));
    format!("{outer}{}{outer}x", round.repeat(rounds))
}

#[test]
fn test_adoption_agency_cannot_bypass_default_max_depth() {
    let result = Soup::parse_with_config(&adoption_html(400, 60, 10), SoupConfig::default());
    assert_matches!(result, Err(ParseError::MaxDepthExceeded { .. }));
}
