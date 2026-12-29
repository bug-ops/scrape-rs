//! Acceptance tests for #373: XML parsing mode.

#![cfg(feature = "xml")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::assert_matches;

use scrape_core::{ParseError, Soup, SoupConfig};

fn strict() -> SoupConfig {
    SoupConfig::builder().strict_mode(true).build()
}

fn xml(input: &str) -> Soup {
    Soup::parse_xml(input, SoupConfig::default()).expect("default mode recovers")
}

fn html_of(input: &str) -> String {
    xml(input).to_html()
}

/// The default mode gives `expected`; the strict mode reports a malformed document.
fn recovers(input: &str, expected: &str) {
    assert_eq!(html_of(input), expected, "{input:?}");
    assert_matches!(
        Soup::parse_xml(input, strict()),
        Err(ParseError::MalformedXml { line: 1.., .. }),
        "{input:?}"
    );
}

#[test]
fn test_names_prefixes_and_case_are_kept() {
    let soup = xml(concat!(
        "\u{feff}<?xml version=\"1.0\"?><!DOCTYPE r><?pi x?>",
        r#"<Feed xmlns:Media="urn:m"><Media:Title lastMod="1">t</Media:Title></Feed>"#,
    ));
    assert_eq!(
        soup.to_html(),
        r#"<Feed xmlns:Media="urn:m"><Media:Title lastMod="1">t</Media:Title></Feed>"#
    );
    let title = soup.find(r"media\:title").expect("selector").expect("prefixed name");
    assert_eq!(title.name(), Some("Media:Title"));
    assert_eq!(title.get("lastMod"), Some("1"));
    assert_eq!(title.get("lastmod"), None);
}

#[test]
fn test_root_pseudo_class_matches_the_document_root() {
    let soup = xml("<urlset><url><loc>u</loc></url></urlset>");
    let roots = soup.find_all(":root").expect("selector");
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].name(), Some("urlset"));
}

#[test]
fn test_link_pseudo_classes_and_title_never_match() {
    let soup = xml(r#"<r><a href="x">l</a><title>T</title><input checked="checked"/></r>"#);
    for selector in [":link", ":any-link", ":checked"] {
        assert_eq!(soup.find_all(selector).expect("selector").len(), 0, "{selector}");
    }
    assert_eq!(soup.title(), None);
}

#[test]
fn test_text_cdata_and_references_join_into_one_node() {
    let soup = xml("<r a=\"&lt;&#65;&#x42;\">a&amp;<![CDATA[<b>]]>&#99;\r\nd\re</r>");
    let root = soup.find("r").expect("selector").expect("r");
    assert_eq!(root.text(), "a&<b>c\nd\ne");
    assert_eq!(root.get("a"), Some("<AB"));
}

#[test]
fn test_unknown_entity_stays_as_written_in_both_modes() {
    let input = r#"<r a="&nbsp;">&nbsp;</r>"#;
    for config in [SoupConfig::default(), strict()] {
        let soup = Soup::parse_xml(input, config).expect("a DTD may declare it");
        let root = soup.find("r").expect("selector").expect("r");
        assert_eq!(root.text(), "&nbsp;");
        assert_eq!(root.get("a"), Some("&nbsp;"));
    }
}

#[test]
fn test_bare_ampersand_is_kept() {
    recovers("<r>x & y</r>", "<r>x &amp; y</r>");
    recovers("<r>&amp y</r>", "<r>&amp;amp y</r>");
    let soup = xml(r#"<r a="1&b=2"/>"#);
    assert_eq!(soup.find("r").expect("selector").expect("r").get("a"), Some("1&b=2"));
    assert_matches!(Soup::parse_xml(r#"<r a="1&b=2"/>"#, strict()), Err(_));
}

#[test]
fn test_disallowed_character_references_are_kept_as_written() {
    for input in ["<r>&#0;</r>", "<r>&#xD800;</r>"] {
        let soup = xml(input);
        let text = soup.find("r").expect("selector").expect("r").text();
        assert_eq!(text, &input[3..input.len() - 4]);
        assert_matches!(Soup::parse_xml(input, strict()), Err(ParseError::MalformedXml { .. }));
    }
}

#[test]
fn test_end_tag_of_an_open_ancestor_closes_down_to_it() {
    recovers("<a><b></a>", "<a><b></b></a>");
}

#[test]
fn test_end_tag_without_open_element_is_ignored() {
    recovers("<a></b>t</a>", "<a>t</a>");
}

#[test]
fn test_unquoted_and_valueless_attributes() {
    recovers("<a k=v d></a>", r#"<a k="v" d=""></a>"#);
}

#[test]
fn test_first_duplicate_attribute_wins() {
    recovers(r#"<a k="1" k="2"></a>"#, r#"<a k="1"></a>"#);
}

#[test]
fn test_open_elements_are_closed_at_the_end() {
    recovers("<a><b>t", "<a><b>t</b></a>");
}

#[test]
fn test_syntax_error_ends_the_input() {
    for input in ["<a><b/><c", "<a><b/><!-- c", "<a><b/><![CDATA[c"] {
        recovers(input, "<a><b></b></a>");
    }
}

#[test]
fn test_content_after_the_root_is_ignored() {
    recovers("<a></a><b></b>", "<a></a>");
    recovers("<a></a>text", "<a></a>");
}

#[test]
fn test_strict_mode_reports_the_line_of_the_error() {
    let result = Soup::parse_xml("<a>\n<b>\n</c></b></a>", strict());
    assert_matches!(result, Err(ParseError::MalformedXml { line: 3, .. }));
}

#[test]
fn test_max_depth_applies_in_both_modes() {
    let input = "<a>".repeat(100_000);
    for strict_mode in [false, true] {
        let config = SoupConfig::builder().max_depth(32).strict_mode(strict_mode).build();
        assert_matches!(
            Soup::parse_xml(&input, config),
            Err(ParseError::MaxDepthExceeded { max_depth: 32, .. })
        );
    }
}

#[test]
fn test_dtd_entities_are_not_expanded() {
    let input = concat!(
        "<!DOCTYPE r [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;\">]>",
        "<r>&b;</r>",
    );
    assert_eq!(xml(input).text(), "&b;");
}

#[test]
fn test_unclosed_tag_in_one_rss_item_does_not_move_later_items() {
    let soup = xml(concat!(
        "<rss><channel><item><title>1<title></item>",
        "<item><title>2</title></item></channel></rss>",
    ));
    let items = soup.find_all("channel > item").expect("selector");
    assert_eq!(items.len(), 2);
    assert_eq!(items[1].text(), "2");
}

#[test]
fn test_whitespace_and_comments_follow_the_config() {
    let input = "<r> <!--c--> </r>";
    assert_eq!(html_of(input), "<r></r>");
    let keep = SoupConfig::builder().preserve_whitespace(true).include_comments(true).build();
    assert_eq!(Soup::parse_xml(input, keep).expect("parse").to_html(), input);
}
