//! Acceptance tests for the query issues #342, #376, #386, #387 and #404.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{
    fmt::Write,
    time::{Duration, Instant},
};

use scrape_core::{CompiledSelector, Soup, SoupConfig, Tag, explain};

fn texts(tags: &[Tag<'_>]) -> Vec<String> {
    tags.iter().map(Tag::text).collect()
}

fn select(html: &str, selector: &str) -> Vec<String> {
    texts(&Soup::parse(html).find_all(selector).expect("valid selector"))
}

#[test]
fn test_find_all_counting_pseudo_classes() {
    let list = "<ul><li>1</li><li>2</li><li>3</li></ul>";
    let cases: &[(&str, &[&str])] = &[
        ("li:nth-child(2)", &["2"]),
        ("li:nth-child(odd)", &["1", "3"]),
        ("li:nth-child(even)", &["2"]),
        ("li:nth-child(n+2)", &["2", "3"]),
        ("li:nth-last-child(1)", &["3"]),
        ("li:nth-last-child(n+2)", &["1", "2"]),
        ("li:first-child", &["1"]),
        ("li:last-child", &["3"]),
    ];

    for (selector, expected) in cases {
        assert_eq!(select(list, selector), *expected, "{selector}");
    }
}

#[test]
fn test_find_all_of_type_pseudo_classes() {
    let html = "<div><h2>h</h2><p>1</p><span>s</span><p>2</p><p>3</p></div>";
    let cases: &[(&str, &[&str])] = &[
        ("p:first-of-type", &["1"]),
        ("p:last-of-type", &["3"]),
        ("p:nth-of-type(2)", &["2"]),
        ("p:nth-last-of-type(2)", &["2"]),
        ("span:only-of-type", &["s"]),
        ("div > :only-of-type", &["h", "s"]),
    ];

    for (selector, expected) in cases {
        assert_eq!(select(html, selector), *expected, "{selector}");
    }
}

fn list_of(siblings: usize) -> Soup {
    Soup::parse(&format!("<ul>{}</ul>", "<li>x</li>".repeat(siblings)))
}

fn time_nth_child(soup: &Soup, siblings: usize) -> Duration {
    let start = Instant::now();
    assert_eq!(soup.find_all("li:nth-child(odd)").expect("valid").len(), siblings / 2);
    start.elapsed()
}

/// #342: the nth-index cache stays, so eight times the siblings costs about eight times, not
/// sixty-four.
#[test]
fn test_find_all_nth_child_scales_linearly() {
    let (few, many) = (list_of(5_000), list_of(40_000));
    let (mut small, mut large) = (Duration::MAX, Duration::MAX);
    for _ in 0..5 {
        small = small.min(time_nth_child(&few, 5_000));
        large = large.min(time_nth_child(&many, 40_000));
    }

    assert!(large < small * 24 + Duration::from_millis(20), "{small:?} -> {large:?}");
}

#[test]
fn test_tag_queries_bind_scope_to_the_start_element() {
    let soup = Soup::parse("<div><p>a</p><section><p>b</p></section></div>");
    let div = soup.find("div").expect("valid").expect("div");

    assert_eq!(texts(&div.find_all(":scope > p").expect("valid")), ["a"]);
    assert_eq!(texts(&div.select(":scope > p").expect("valid")), ["a"]);
    assert_eq!(div.find(":scope > p").expect("valid").map(|p| p.text()), Some("a".into()));
    assert_eq!(div.select_text(":scope > p").expect("valid"), ["a"]);
    assert_eq!(div.select_attr(":scope > p", "id").expect("valid"), [None]);
    assert_eq!(texts(&div.find_all(":scope p").expect("valid")), ["a", "b"]);
}

#[test]
fn test_tag_compiled_queries_bind_scope_to_the_start_element() {
    let soup = Soup::parse("<div><p>a</p><section><p>b</p></section></div>");
    let div = soup.find("div").expect("valid").expect("div");
    let selector = CompiledSelector::compile(":scope > p").expect("valid");

    assert_eq!(texts(&div.select_compiled(&selector)), ["a"]);
    assert_eq!(div.find_compiled(&selector).map(|p| p.text()), Some("a".into()));
}

#[test]
fn test_closest_scope_never_matches_an_ancestor() {
    let soup = Soup::parse("<div><p id=x>a</p></div>");
    let p = soup.find("p").expect("valid").expect("p");

    assert_eq!(p.closest(":scope").expect("valid"), None);
}

#[test]
fn test_compiled_queries_return_what_string_queries_return() {
    let soup = Soup::parse(
        "<div id=d class=k><p id=d class='k j'>1</p><p class=k>2</p></div><p class=j>3</p>",
    );
    let div = soup.find("div").expect("valid").expect("div");

    for source in ["#d", ".k", ".j", "#missing", ".missing", "p.k"] {
        let compiled = CompiledSelector::compile(source).expect("valid");

        assert_eq!(soup.find_compiled(&compiled), soup.find(source).expect("valid"), "{source}");
        assert_eq!(
            soup.select_compiled(&compiled),
            soup.find_all(source).expect("valid"),
            "{source}"
        );
        assert_eq!(
            div.select_compiled(&compiled),
            div.find_all(source).expect("valid"),
            "{source}"
        );
    }
}

/// #376: a compiled `#id` or `.class` is answered by the index, not by a walk of the tree.
#[test]
fn test_find_compiled_uses_the_index() {
    let mut html = String::new();
    for i in 0..20_000 {
        writeln!(html, "<p id=i{i}>x</p>").expect("write");
    }
    html.push_str("<p class=last>y</p>");
    let soup = Soup::parse(&html);
    let scan = CompiledSelector::compile("body p#i19999").expect("valid");

    for source in ["#i19999", ".last"] {
        let compiled = CompiledSelector::compile(source).expect("valid");
        let start = Instant::now();
        for _ in 0..50 {
            assert!(soup.find_compiled(&scan).is_some());
        }
        let walking = start.elapsed();

        let start = Instant::now();
        for _ in 0..50 {
            assert!(soup.find_compiled(&compiled).is_some());
            assert_eq!(soup.select_compiled(&compiled).len(), 1);
        }
        let indexed = start.elapsed();

        assert!(indexed < walking / 10, "{source}: {indexed:?} against a walk of {walking:?}");
    }
}

#[test]
fn test_explain_specificity_follows_the_css_rules() {
    let cases = [
        ("li:first-child", (0, 1, 1)),
        ("li:nth-child(2)", (0, 1, 1)),
        ("li:empty", (0, 1, 1)),
        ("p:root", (0, 1, 1)),
        (":not(#a)", (1, 0, 0)),
        ("#a, .b, div", (1, 0, 0)),
        ("div, .b, #a", (1, 0, 0)),
        ("ul > li.x[href]#y", (1, 2, 2)),
    ];

    for (selector, expected) in cases {
        let specificity = explain(selector).expect("valid").specificity;
        assert_eq!(
            (specificity.ids, specificity.classes, specificity.elements),
            expected,
            "{selector}"
        );
    }
}

/// #386: the 10-bit fields of `selectors` clamp at 1023.
#[test]
fn test_explain_specificity_clamps_at_1023() {
    let specificity = explain(&".a".repeat(1100)).expect("valid").specificity;

    assert_eq!((specificity.ids, specificity.classes, specificity.elements), (0, 1023, 0));
}

#[test]
fn test_invalid_selector_error_has_a_position() {
    let soup = Soup::parse_with_config("<p>x</p>", SoupConfig::default()).expect("parses");
    let error = soup.find("div[").expect_err("invalid");

    assert_eq!(error.line(), Some(1));
    assert_eq!(error.column(), Some(5));
    assert!(error.span().is_some());

    let message = error.to_string();
    let reason = message
        .strip_prefix("invalid selector at line 1, column 5: ")
        .unwrap_or_else(|| panic!("unexpected text: {message}"));
    assert!(!reason.is_empty() && !reason.contains("invalid selector"), "{message}");
}

#[test]
fn test_invalid_selector_error_counts_lines_from_one() {
    let error = CompiledSelector::compile("div,\n[").expect_err("invalid");

    assert_eq!(error.line(), Some(2), "{error}");
}
