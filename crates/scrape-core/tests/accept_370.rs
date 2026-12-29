//! Acceptance tests for #370: `:-scrape-contains()`.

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

const HTML: &str = "<p id=a>Price</p><p id=b>price</p><div id=c><span id=d>Pri</span>ce</div>";

#[test]
fn test_contains_is_a_case_sensitive_substring_of_the_text() {
    assert_eq!(ids(HTML, "p:-scrape-contains(\"Price\")"), ["a"]);
    assert_eq!(ids(HTML, "p:-scrape-contains('ric')"), ["a", "b"]);
    assert_eq!(ids(HTML, "div:-scrape-contains(\"Price\")"), ["c"]);
    assert_eq!(ids(HTML, "p:-scrape-contains(\"zzz\")"), Vec::<String>::new());
}

#[test]
fn test_contains_takes_one_quoted_non_empty_string() {
    assert_eq!(ids(HTML, "p:-scrape-contains(\"Price\")"), ["a"]);
    for selector in [
        "p:-scrape-contains(\"\")",
        "p:-scrape-contains(Price)",
        "p:-scrape-contains()",
        "p:-scrape-contains(\"a\", \"b\")",
        "p:contains(\"Price\")",
    ] {
        assert_invalid(selector);
    }
}
