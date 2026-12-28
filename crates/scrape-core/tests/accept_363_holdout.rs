//! Holdout acceptance tests for #363.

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

#[test]
fn test_has_with_sibling_combinators() {
    let html = "<div id=a></div><p></p><i></i><div id=b></div>";

    assert_eq!(ids(html, "div:has(+ p)"), ["a"]);
    assert_eq!(ids(html, "div:has(~ i)"), ["a"]);
}

#[test]
fn test_nth_last_child_of_counts_from_the_end() {
    let html = "<ul><li id=a class=k></li><li id=b class=k></li><li id=c></li></ul>";

    assert_eq!(ids(html, "li:nth-last-child(1 of .k)"), ["b"]);
}

#[test]
fn test_ids_inside_nested_lists_do_not_narrow_the_search() {
    assert_eq!(ids("<i id=x></i><i id=y></i><i id=z></i>", ":is(#x, #y)"), ["x", "y"]);
    assert_eq!(ids("<div id=a><b id=x></b></div>", "div:has(#x)"), ["a"]);
    assert_eq!(ids("<p id=a></p><p id=b></p>", "p:not(:is(#a))"), ["b"]);
}

#[test]
fn test_template_contents_and_pseudo_elements() {
    assert_eq!(
        ids("<div id=a><template><b></b></template></div>", "div:has(b)"),
        Vec::<String>::new()
    );
    assert_invalid("li:has(b::before)");
}
