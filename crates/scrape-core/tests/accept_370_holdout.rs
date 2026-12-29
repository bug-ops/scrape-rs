//! Holdout acceptance tests for #370.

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

#[test]
fn test_cell_next_to_a_label() {
    let html = "<table><tr><td>Price</td><td id=v>5</td></tr></table>";

    assert_eq!(ids(html, "td:-scrape-contains(\"Price\") + td"), ["v"]);
}
