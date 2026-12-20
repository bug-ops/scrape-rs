//! Acceptance tests for #274 and follow-up F1: indexed fast path, class tokenization, `explain`.

use scrape_core::{NodeId, OptimizationHint, QueryError, Soup, explain};

fn ids(soup: &Soup, selector: &str) -> Vec<NodeId> {
    let Ok(tags) = soup.find_all(selector) else { panic!("selector {selector:?} rejected") };
    tags.iter().map(scrape_core::Tag::node_id).collect()
}

/// `*#x` / `*.x` bypass the fast path, so they are the full-matcher reference.
fn assert_fast_matches_full(html: &str, simple: &str, expected_count: usize) {
    let soup = Soup::parse(html);
    let full = ids(&soup, &format!("*{simple}"));
    assert_eq!(full.len(), expected_count, "full matcher, {simple} in {html:?}");
    assert_eq!(ids(&soup, simple), full, "find_all({simple}) in {html:?}");
    let Ok(found) = soup.find(simple) else { panic!("selector {simple:?} rejected") };
    let first = found.map(|t| t.node_id());
    assert_eq!(first, full.first().copied(), "find({simple}) in {html:?}");
}

#[test]
fn test_find_invalid_identifier_is_an_error() {
    let soup = Soup::parse("<div id=\"123\" class=\"123\">x</div>");

    for selector in ["#123", ".123"] {
        assert!(
            matches!(soup.find(selector), Err(QueryError::InvalidSelector { .. })),
            "find({selector})"
        );
        assert!(
            matches!(soup.find_all(selector), Err(QueryError::InvalidSelector { .. })),
            "find_all({selector})"
        );
    }
}

#[test]
fn test_find_escaped_identifier_matches_unescaped_value() {
    let soup = Soup::parse("<div id=\"foo@bar\" class=\"a:b\">x</div>");

    for selector in ["#foo\\@bar", ".a\\:b"] {
        assert!(soup.find(selector).unwrap().is_some(), "find({selector})");
        assert_eq!(soup.find_all(selector).unwrap().len(), 1, "find_all({selector})");
    }
}

#[test]
fn test_find_all_duplicate_id_returns_all_in_document_order() {
    assert_fast_matches_full("<p id=\"dup\">1</p><p id=\"dup\">2</p>", "#dup", 2);
}

#[test]
fn test_find_all_repeated_class_token_returns_element_once() {
    assert_fast_matches_full("<p class=\"a a\">1</p>", ".a", 1);
}

#[test]
fn test_find_all_template_contents_are_not_matched() {
    let html = "<template><p id=\"t\" class=\"t\">x</p></template><p id=\"v\">y</p>";

    assert_fast_matches_full(html, "#t", 0);
    assert_fast_matches_full(html, ".t", 0);
}

#[test]
fn test_find_all_foster_parented_elements_keep_document_order() {
    let html = "<table><tr><td class=\"a\" id=\"d\">cell</td></tr><div class=\"a\" \
                id=\"d\">fostered</div></table>";

    assert_fast_matches_full(html, ".a", 2);
    assert_fast_matches_full(html, "#d", 2);
}

#[test]
fn test_class_tokens_split_on_ascii_whitespace_only() {
    for separator in [' ', '\t', '\n', '\r', '\x0c'] {
        let html = format!("<p class=\"long-class-name-one{separator}b\">x</p>");
        assert_fast_matches_full(&html, ".b", 1);
        let soup = Soup::parse(&html);
        let p = soup.find("p").unwrap().unwrap();
        assert!(p.has_class("b"), "has_class after {separator:?}");
    }
}

#[test]
fn test_class_tokens_non_ascii_whitespace_is_part_of_the_token() {
    for separator in ['\u{a0}', '\u{2003}', '\x0b'] {
        let html = format!("<p class=\"a{separator}b\">x</p>");
        assert_fast_matches_full(&html, ".a", 0);
        let soup = Soup::parse(&html);
        let p = soup.find("p").unwrap().unwrap();
        assert!(!p.has_class("a"), "has_class across {separator:?}");
    }
}

#[test]
fn test_explain_whitespace_in_attribute_value_is_not_a_descendant_selector() {
    let explanation = explain("[attr=\"a b\"]").unwrap();

    assert!(!explanation.description.contains("descendant"), "{}", explanation.description);
    assert!(
        !explanation.performance_notes.iter().any(|n| n.contains("descendant")),
        "{:?}",
        explanation.performance_notes
    );
    assert!(
        !explanation
            .hints
            .iter()
            .any(|h| matches!(h, OptimizationHint::PreferChildCombinator { .. }))
    );
}

#[test]
fn test_explain_asterisk_in_attribute_value_is_not_universal() {
    let explanation = explain("[data-x=\"*\"]").unwrap();

    assert!(
        !explanation.hints.iter().any(|h| matches!(h, OptimizationHint::AvoidUniversalSelector)),
        "{:?}",
        explanation.hints
    );
}

#[test]
fn test_explain_compound_id_class_is_not_optimal() {
    let explanation = explain("#a.b").unwrap();

    assert!(
        !explanation.hints.iter().any(|h| matches!(h, OptimizationHint::Optimal)),
        "{:?}",
        explanation.hints
    );
}
