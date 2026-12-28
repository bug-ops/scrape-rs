//! Acceptance tests for #365: separator and strip options for text extraction.

use scrape_core::{Soup, TextOptions};

const HTML: &str =
    "<ul>\n <li class=\"a\"> one <b>x</b></li>\n <li><input type=checkbox checked></li>\n</ul>";

#[test]
fn test_separator_and_strip_on_an_element_and_the_document() {
    let soup = Soup::parse(HTML);
    let ul = soup.find("ul").expect("selector").expect("ul");
    let options = TextOptions::new().separator("|").strip(true);

    assert_eq!(ul.text_with(&options), "one|x");
    assert_eq!(soup.text_with(&options), "one|x");
}

#[test]
fn test_separator_and_strip_are_independent() {
    let soup = Soup::parse(HTML);
    let ul = soup.find("ul").expect("selector").expect("ul");

    assert_eq!(ul.text_with(&TextOptions::new().separator("|")), " one |x");
    assert_eq!(ul.text_with(&TextOptions::new().strip(true)), "onex");
}

#[test]
fn test_default_options_equal_text() {
    let soup = Soup::parse(HTML);
    let ul = soup.find("ul").expect("selector").expect("ul");

    assert_eq!(ul.text_with(&TextOptions::new()), ul.text());
    assert_eq!(soup.text_with(&TextOptions::new()), soup.text());
}
