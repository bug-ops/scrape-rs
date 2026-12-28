//! Acceptance tests for #363: `:has`, `:is`, `:where` and `:nth-child(of S)`.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use scrape_core::Soup;

fn ids(html: &str, selector: &str) -> Vec<String> {
    Soup::parse(html)
        .find_all(selector)
        .expect(selector)
        .iter()
        .map(|tag| tag.get("id").unwrap_or("?").to_owned())
        .collect()
}

fn assert_invalid(selector: &str) {
    assert!(Soup::parse("<p></p>").find_all(selector).is_err(), "{selector} is accepted");
}

const LIST: &str = "<ul><li id=a><b>x</b></li><li id=b>y</li></ul>";

#[test]
fn test_has_selects_by_content() {
    assert_eq!(ids(LIST, "li:has(b)"), ["a"]);
    assert_eq!(ids("<div id=a><p></p></div><div id=b><i><p></p></i></div>", "div:has(> p)"), ["a"]);
}

#[test]
fn test_is_and_where_group_alternatives_in_document_order() {
    let html = "<div id=a class=a></div><div id=c></div><div id=b class='a b'></div>";

    assert_eq!(ids(html, "div:is(.b, .a)"), ["a", "b"]);
    assert_eq!(ids("<div><p id=a></p></div><p id=b></p>", ":where(div) p"), ["a"]);
}

#[test]
fn test_nth_child_of_counts_matching_siblings() {
    let html = "<div><h2></h2><p id=a></p><p id=b></p></div>";

    assert_eq!(ids(html, "p:nth-child(1 of p)"), ["a"]);
    assert_eq!(ids(html, "p:nth-child(0 of p)"), Vec::<String>::new());
}

#[test]
fn test_invalid_arguments_are_rejected_strictly() {
    assert_eq!(ids(LIST, ":is(#a, #b)"), ["a", "b"]);
    for selector in [
        "div:has()",
        ":is()",
        "p:nth-child(1 of)",
        ":is(.a, :bogus)",
        ":where(.a, :bogus)",
        ":has(p:has(a))",
        ":has(:is(:has(a)))",
    ] {
        assert_invalid(selector);
    }
}

#[test]
fn test_scoped_queries_return_descendants_and_look_at_the_whole_document() {
    let soup = Soup::parse("<section class=s><div id=d><p id=a></p></div></section>");
    let div = soup.find("#d").expect("selector").expect("div");

    let found = div.find_all(":is(.s p, div)").expect("selector");

    assert_eq!(found.iter().filter_map(|t| t.get("id")).collect::<Vec<_>>(), ["a"]);
}

#[test]
fn test_explain_reports_css_specificity_and_never_optimal() {
    for (selector, expected) in [
        (":is(#a, .b)", (1, 0, 0)),
        ("div:has(#x)", (1, 0, 1)),
        ("li:nth-child(1 of .k)", (0, 2, 1)),
        ("p:where(#a)", (0, 0, 1)),
    ] {
        let explanation = scrape_core::explain(selector).expect(selector);
        let s = explanation.specificity;
        assert_eq!((s.ids, s.classes, s.elements), expected, "{selector}");
        assert!(!explanation.hints.contains(&scrape_core::OptimizationHint::Optimal), "{selector}");
    }
}
