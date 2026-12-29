//! Acceptance tests for #416, #449, #435, #451 and #442.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use scrape_core::{
    Soup, SoupConfig,
    query::{Filter, find_by_filter},
};

fn first<'a>(soup: &'a Soup, selector: &str) -> scrape_core::Tag<'a> {
    soup.find(selector).expect("selector").expect(selector)
}

#[test]
fn test_get_and_has_attr_ignore_name_case_on_html() {
    let soup = Soup::parse(r#"<a HREF="/x" Data-K="1">l</a>"#);
    let a = first(&soup, "a");
    assert_eq!(a.get("HREF"), Some("/x"));
    assert_eq!(a.get("data-K"), Some("1"));
    assert!(a.has_attr("Href"));
}

#[test]
fn test_select_attr_and_filter_ignore_name_case_on_html() {
    let soup = Soup::parse(r#"<a href="/x">l</a>"#);
    assert_eq!(soup.select_attr("a", "HREF").expect("selector"), [Some("/x".to_owned())]);
    let doc = soup.document();
    assert_eq!(find_by_filter(doc, &Filter::new().has_attr("HREF")).len(), 1);
    assert_eq!(find_by_filter(doc, &Filter::new().attr("Href", "/x")).len(), 1);
}

#[test]
fn test_get_is_case_sensitive_on_svg() {
    let soup = Soup::parse(r#"<svg viewBox="0 0 1 1"></svg>"#);
    let svg = first(&soup, "svg");
    assert_eq!(svg.get("viewBox"), Some("0 0 1 1"));
    assert_eq!(svg.get("VIEWBOX"), None);
    assert!(!svg.has_attr("viewbox"));
}

#[test]
fn test_empty_contains_argument_names_the_problem() {
    let selector = r#"p:-scrape-contains("")"#;
    let error = Soup::parse("<p>x</p>").find_all(selector).expect_err("empty argument");
    assert!(error.to_string().contains("empty"), "{error}");
    let span = error.span().expect("span");
    assert_eq!((span.start.offset, span.end.offset), (19, 21));
}

#[test]
fn test_selector_error_spans_cover_offending_token() {
    for (selector, start, end) in [
        ("li:hover span.x > a", 3, 8),
        ("li:first-child a:hover", 17, 22),
        ("p:first-child::before", 15, 21),
        ("a:checked, b:hover", 13, 18),
        ("a > b > > c", 8, 9),
        ("div,,p", 4, 5),
        ("a >", 3, 3),
        ("[href ~ x]", 0, 10),
        ("p:not(.a, ..b) q", 2, 14),
    ] {
        let error = Soup::parse("").find_all(selector).expect_err(selector);
        let span = error.span().expect("span");
        assert_eq!((span.start.offset, span.end.offset), (start, end), "{selector}");
    }
}

#[test]
fn test_text_is_independent_of_include_comments() {
    let with_comments = SoupConfig::builder().include_comments(true).build();
    for html in [
        "<td>&#32;</body><!--c-->a",
        "<p>a</p></body> <!--c--> <!--d-->b",
        "<table> <!--c-->x</table>",
        "<table>a<!--c--> </table>",
        "<div> <!--c--> </div></html><!--e--> z",
    ] {
        let kept = Soup::parse_with_config(html, with_comments.clone()).expect("parse");
        assert_eq!(Soup::parse(html).text(), kept.text(), "{html}");
    }
}

#[test]
fn test_space_after_body_end_tag_survives_skipped_comment() {
    let soup = Soup::parse("<td>&#32;</body><!--c-->a");
    assert_eq!(first(&soup, "body").text(), " a");
}

fn selected_content(options: &str) -> String {
    let html =
        format!("<select><button><selectedcontent></selectedcontent></button>{options}</select>");
    let soup = Soup::parse(&html);
    first(&soup, "selectedcontent").text()
}

#[test]
fn test_selectedcontent_shows_selected_option() {
    assert_eq!(selected_content("<option selected>A</option>"), "A");
    assert_eq!(selected_content("<option>A</option><option selected>B</option>"), "B");
}

#[test]
fn test_selectedcontent_defaults_to_first_enabled_option() {
    assert_eq!(selected_content("<option>A</option><option>B</option>"), "A");
    assert_eq!(selected_content("<option disabled>A</option><option>B</option>"), "B");
}

#[test]
fn test_selectedcontent_last_selected_option_wins() {
    assert_eq!(selected_content("<option selected>A</option><option selected>B</option>"), "B");
}

#[test]
fn test_selectedcontent_stays_empty_for_multiple_select() {
    let soup = Soup::parse(
        "<select multiple><button><selectedcontent></selectedcontent></button><option \
         selected>A</option></select>",
    );
    assert_eq!(first(&soup, "selectedcontent").text(), "");
}
