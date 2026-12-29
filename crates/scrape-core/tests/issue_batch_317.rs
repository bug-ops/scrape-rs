//! Regression tests for #317, #318, #316 and #315.

use std::assert_matches;

use scrape_core::{Error, QueryError, Soup, SoupConfig};

const NBSP: char = '\u{a0}';
const IDEOGRAPHIC_SPACE: char = '\u{3000}';

#[test]
fn test_non_ascii_space_text_between_elements_is_kept() {
    for space in [NBSP, IDEOGRAPHIC_SPACE] {
        let soup = Soup::parse(&format!("<p><b>New</b>{space}<b>York</b></p>"));
        let p = soup.find("p").unwrap().unwrap();

        assert_eq!(p.text(), format!("New{space}York"));
    }
}

#[test]
fn test_non_ascii_space_only_cell_is_kept_and_not_empty() {
    let soup = Soup::parse("<table><tr><td>&nbsp;</td></tr></table>");

    assert_eq!(soup.find("td").unwrap().unwrap().text(), NBSP.to_string());
    assert!(soup.find("td:empty").unwrap().is_none());
}

#[test]
fn test_foster_parented_non_ascii_space_is_kept() {
    let soup = Soup::parse("<table>&#x3000;</table>");

    assert!(soup.text().contains(IDEOGRAPHIC_SPACE));
}

#[test]
fn test_non_ascii_space_only_input_is_not_empty() {
    let input = NBSP.to_string();
    let parsed = Soup::parse_with_config(&input, SoupConfig::default()).unwrap();
    let fragment = Soup::parse_fragment(&input);

    assert_eq!(parsed.text(), input);
    assert_eq!(fragment.text(), input);
    assert!(scrape_core::Parser::parse(&scrape_core::Html5everParser, &input).is_ok());
}

#[test]
fn test_fragment_root_has_no_parent() {
    let soup = Soup::parse_fragment("<div><p>x</p></div>");
    let root = soup.root().unwrap();

    assert_eq!(root.name(), Some("div"));
    assert!(root.parent().is_none());
    assert_eq!(root.ancestors().count(), 0);
    assert!(soup.find("html div").unwrap().is_none());
}

#[test]
fn test_comments_after_root_are_kept() {
    let config = SoupConfig::builder().include_comments(true).build();

    let soup = Soup::parse_with_config(
        "<!--head--><!DOCTYPE html><p>x</p></body></html><!--tail-->",
        config,
    )
    .unwrap();
    let html = soup.to_html();

    assert!(html.find("<!--head-->").unwrap() < html.find("<p>").unwrap(), "{html}");
    assert!(html.find("<!--tail-->").unwrap() > html.find("</body>").unwrap(), "{html}");
}

#[test]
fn test_query_error_converts_into_error() {
    fn query(soup: &Soup) -> scrape_core::Result<()> {
        soup.find("div[")?;
        Ok(())
    }

    let error = query(&Soup::parse("<div></div>")).unwrap_err();

    assert_matches!(error, Error::Query(QueryError::InvalidSelector { .. }), "{error:?}");
    assert!(std::error::Error::source(&error).is_some());
}
