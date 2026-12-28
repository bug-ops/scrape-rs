//! Acceptance tests for #368 (`Tag::matches`) and #384 (document lifetimes).

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use scrape_core::{CompiledSelector, Soup, Tag};

fn first<'a>(soup: &'a Soup, selector: &str) -> Tag<'a> {
    soup.find(selector).expect("valid selector").expect(selector)
}

#[test]
fn test_matches_agrees_with_the_document_wide_query() {
    let soup = Soup::parse(
        "<div id=d><ul><li class=a>1</li><li>2</li></ul><p>3</p></div><p class=a>4</p>",
    );
    let elements = soup.find_all("*").expect("valid");

    for source in ["li", ".a", "#d", "div p", "ul > li:nth-child(2)", "p, li", "li + li", "a"] {
        let found = soup.find_all(source).expect("valid");
        let compiled = CompiledSelector::compile(source).expect("valid");
        for tag in &elements {
            let expected = found.contains(tag);
            assert_eq!(tag.matches(source).expect("valid"), expected, "{source} {tag:?}");
            assert_eq!(tag.matches_compiled(&compiled), expected, "{source} {tag:?}");
        }
    }
}

#[test]
fn test_matches_scope_is_the_tag_itself() {
    let soup = Soup::parse("<div><p>x</p></div>");
    let p = first(&soup, "p");

    assert!(p.matches(":scope").expect("valid"));
    assert!(p.matches("div > :scope").expect("valid"));
    assert!(!p.matches(":scope > p").expect("valid"));
}

#[test]
fn test_matches_invalid_selector_is_an_error() {
    let soup = Soup::parse("<p>x</p>");

    assert!(first(&soup, "p").matches("p[").is_err());
}

fn href(soup: &Soup) -> Option<&str> {
    first(soup, "a").get("href")
}

fn name(soup: &Soup) -> Option<&str> {
    first(soup, "a").name()
}

fn classes(soup: &Soup) -> impl Iterator<Item = &str> {
    first(soup, "a").classes()
}

fn title(soup: &Soup) -> Option<&str> {
    first(soup, "a").attrs()?.get("title")
}

#[test]
fn test_accessor_results_outlive_the_tag() {
    let soup = Soup::parse("<a href=/x class='k j' title=t>l</a>");

    assert_eq!(href(&soup), Some("/x"));
    assert_eq!(name(&soup), Some("a"));
    assert_eq!(classes(&soup).collect::<Vec<_>>(), ["k", "j"]);
    assert_eq!(title(&soup), Some("t"));
}
