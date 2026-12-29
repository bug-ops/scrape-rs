//! Tests for parser module.

use std::assert_matches;

use super::{Html5everParser, ParseError, Parser};
use crate::{
    SoupConfig,
    dom::{Document, Namespace, NodeId, NodeKind},
};

#[test]
fn test_parse_config_default() {
    let config = SoupConfig::default();
    assert_eq!(config.max_depth, 512);
    assert!(!config.preserve_whitespace);
    assert!(!config.include_comments);
}

#[test]
fn test_parse_config_custom() {
    let config = SoupConfig {
        max_depth: 256,
        preserve_whitespace: true,
        include_comments: true,
        strict_mode: false,
        ..SoupConfig::default()
    };
    assert_eq!(config.max_depth, 256);
    assert!(config.preserve_whitespace);
    assert!(config.include_comments);
}

#[test]
fn test_parse_simple_html() {
    let parser = Html5everParser;
    let doc = parser.parse("<html><body><h1>Hello</h1></body></html>");

    assert!(doc.is_ok());
    let doc = doc.unwrap();
    assert!(doc.root().is_some());
    assert!(!doc.is_empty());
}

#[test]
fn test_parse_empty_input() {
    let parser = Html5everParser;
    let result = parser.parse("");

    assert_matches!(result, Err(ParseError::EmptyInput));
}

#[test]
fn test_parse_whitespace_only() {
    let parser = Html5everParser;
    let result = parser.parse("   \n\t   ");

    assert_matches!(result, Err(ParseError::EmptyInput));
}

#[test]
fn test_parse_with_max_depth_exceeded() {
    let parser = Html5everParser;
    let config = SoupConfig { max_depth: 3, ..Default::default() };

    // Create HTML with depth > 3
    let html = "<div><div><div><div><div>deep</div></div></div></div></div>";
    let result = parser.parse_with_config(html, &config);

    assert_matches!(result, Err(ParseError::MaxDepthExceeded { max_depth: 3, .. }));
}

#[test]
fn test_parse_with_max_depth_zero() {
    let parser = Html5everParser;
    let config = SoupConfig { max_depth: 0, ..Default::default() };

    // Any HTML should fail immediately at depth 0 since the document node is at depth 1
    let html = "<div>text</div>";
    let result = parser.parse_with_config(html, &config);

    assert_matches!(result, Err(ParseError::MaxDepthExceeded { max_depth: 0, .. }));
}

#[test]
fn test_parse_malformed_html_no_panic() {
    let parser = Html5everParser;

    // Various malformed HTML inputs
    let malformed_inputs = [
        "<div><span>",
        "</div>text",
        "<div attr=>",
        "<<<>>>",
        "<div <span>",
        "<html><html><html>",
        "<div></span></div>",
    ];

    for input in malformed_inputs {
        let result = parser.parse(input);
        // Should not panic, may succeed or return error
        assert!(result.is_ok() || result.is_err(), "Input '{input}' caused unexpected behavior");
    }
}

#[test]
fn test_parse_preserves_attributes() {
    fn find_anchor(doc: &Document, node_id: NodeId) -> Option<&crate::dom::Node> {
        let node = doc.get(node_id)?;
        if let NodeKind::Element { name, .. } = &node.kind
            && name == "a"
        {
            return Some(node);
        }
        for child_id in doc.children(node_id) {
            if let Some(found) = find_anchor(doc, child_id) {
                return Some(found);
            }
        }
        None
    }

    let parser = Html5everParser;
    let doc = parser
        .parse(r#"<a href="https://example.com" class="link" data-id="123">Link</a>"#)
        .unwrap();

    let root_id = doc.root().unwrap();
    let anchor = find_anchor(&doc, root_id).expect("Should find anchor element");
    if let NodeKind::Element { attributes, .. } = &anchor.kind {
        assert_eq!(attributes.get("href"), Some("https://example.com"));
        assert_eq!(attributes.get("class"), Some("link"));
        assert_eq!(attributes.get("data-id"), Some("123"));
    } else {
        panic!("Expected element node");
    }
}

#[test]
fn test_parse_with_comments_included() {
    let parser = Html5everParser;
    let config = SoupConfig { include_comments: true, ..Default::default() };

    let doc = parser.parse_with_config("<div><!-- comment --></div>", &config).unwrap();

    let has_comment = doc.nodes().any(|(_, node)| node.kind.is_comment());
    assert!(has_comment, "Should include comment node");
}

#[test]
fn test_parse_without_comments() {
    let parser = Html5everParser;
    let config = SoupConfig { include_comments: false, ..Default::default() };

    let doc = parser.parse_with_config("<div><!-- comment --></div>", &config).unwrap();

    let has_comment = doc.nodes().any(|(_, node)| node.kind.is_comment());
    assert!(!has_comment, "Should not include comment node");
}

#[test]
fn test_parse_skips_whitespace_text() {
    let parser = Html5everParser;
    let config = SoupConfig { preserve_whitespace: false, ..Default::default() };

    let doc = parser.parse_with_config("<div>   \n   </div>", &config).unwrap();

    let has_whitespace_only_text = doc.nodes().any(|(_, node)| {
        if let NodeKind::Text { content } = &node.kind { content.trim().is_empty() } else { false }
    });
    assert!(!has_whitespace_only_text, "Should not include whitespace-only text");
}

#[test]
fn test_parse_preserves_whitespace_when_configured() {
    let parser = Html5everParser;
    let config = SoupConfig { preserve_whitespace: true, ..Default::default() };

    let doc = parser.parse_with_config("<pre>   spaces   </pre>", &config).unwrap();

    let has_text_with_spaces = doc.nodes().any(|(_, node)| {
        if let NodeKind::Text { content } = &node.kind { content.contains("   ") } else { false }
    });
    assert!(has_text_with_spaces, "Should preserve whitespace in text");
}

#[test]
fn test_parse_captures_text_content() {
    let parser = Html5everParser;
    let doc = parser.parse("<div>Hello World</div>").unwrap();

    let has_text = doc.nodes().any(|(_, node)| {
        if let NodeKind::Text { content } = &node.kind { content == "Hello World" } else { false }
    });
    assert!(has_text, "Should capture text content");
}

#[test]
fn test_parse_tag_names_lowercase() {
    let parser = Html5everParser;
    let doc = parser.parse("<DIV><SPAN>Text</SPAN></DIV>").unwrap();

    let all_lowercase = doc.nodes().all(|(_, node)| {
        if let NodeKind::Element { name, .. } = &node.kind {
            *name == name.to_lowercase()
        } else {
            true
        }
    });
    assert!(all_lowercase, "All tag names should be lowercase");
}

#[test]
fn test_parse_sibling_relationships() {
    let parser = Html5everParser;
    let doc = parser.parse("<ul><li>A</li><li>B</li><li>C</li></ul>").unwrap();

    // Find ul element
    let ul_id = doc.nodes().find(|(_, node)| node.kind.tag_name() == Some("ul")).map(|(id, _)| id);

    if let Some(ul_id) = ul_id {
        // Should have li children with proper sibling links
        let li_children: Vec<_> = doc
            .children(ul_id)
            .filter(|id| doc.get(*id).is_some_and(|n| n.kind.tag_name() == Some("li")))
            .collect();

        assert!(li_children.len() >= 3, "Should have at least 3 li children");

        // Check sibling links
        if li_children.len() >= 2 {
            let first = doc.get(li_children[0]).unwrap();
            let second = doc.get(li_children[1]).unwrap();

            assert_eq!(first.next_sibling, Some(li_children[1]));
            assert_eq!(second.prev_sibling, Some(li_children[0]));
        }
    }
}

#[test]
fn test_parse_unicode_content() {
    let parser = Html5everParser;
    let doc = parser.parse("<div>Hello</div>").unwrap();

    let has_emoji = doc.nodes().any(|(_, node)| {
        if let NodeKind::Text { content } = &node.kind { content.contains("Hello") } else { false }
    });
    assert!(has_emoji, "Should handle unicode content");
}

#[test]
fn test_default_parser() {
    let parser = Html5everParser;
    let doc = parser.parse("<p>Test</p>").unwrap();
    assert!(doc.root().is_some());
}

#[test]
fn test_parse_records_element_namespaces() {
    let doc = Html5everParser
        .parse(
            "<p></p><svg><title></title><foreignObject><b></b></foreignObject></svg><math></math>",
        )
        .unwrap();
    let namespace_of = |tag: &str| {
        doc.nodes().find_map(|(_, node)| match &node.kind {
            NodeKind::Element { name, namespace, .. } if name == tag => Some(*namespace),
            _ => None,
        })
    };

    assert_eq!(namespace_of("p"), Some(Namespace::Html));
    assert_eq!(namespace_of("svg"), Some(Namespace::Svg));
    assert_eq!(namespace_of("title"), Some(Namespace::Svg));
    assert_eq!(namespace_of("b"), Some(Namespace::Html));
    assert_eq!(namespace_of("math"), Some(Namespace::MathMl));
}

#[test]
fn test_repeated_body_tags_append_only_missing_attributes_in_order() {
    let doc = Html5everParser.parse("<body b=1 a=2><body c=3 a=4><body d=5 c=6>").unwrap();
    let body = doc
        .nodes()
        .find_map(|(_, node)| (node.kind.tag_name() == Some("body")).then_some(node))
        .expect("document has a body");

    let attributes = body.kind.attributes().expect("body is an element");

    assert_eq!(
        attributes.iter().collect::<Vec<_>>(),
        [("b", "1"), ("a", "2"), ("c", "3"), ("d", "5")]
    );
}

#[test]
fn test_id_and_class_from_repeated_tags_are_queryable() {
    let soup = crate::Soup::parse("<html><body a=1><body id=x class=y><html id=r class=s>");

    for (name, id, class) in [("body", "x", "y"), ("html", "r", "s")] {
        let tag = soup.find(name).unwrap().expect("the parser builds it");

        assert_eq!((tag.get("id"), tag.get("class")), (Some(id), Some(class)), "{name}");
        assert!(tag.has_class(class), "{name}");
        for selector in [format!("#{id}"), format!(".{class}")] {
            let found = soup.find(&selector).unwrap().map(|found| found.node_id());

            assert_eq!(found, Some(tag.node_id()), "{selector}");
        }
    }
}

/// Parses a `select` with the given attributes, `selectedcontent` children and options.
fn parse_select(attributes: &str, content: &str, options: &str) -> crate::Soup {
    crate::Soup::parse(&format!(
        "<select{attributes}><button><selectedcontent>{content}</selectedcontent></\
         button>{options}</select>"
    ))
}

fn selected_content(soup: &crate::Soup) -> String {
    soup.find("selectedcontent").unwrap().expect("the select has one").inner_html()
}

#[test]
fn test_selected_content_of_options_without_end_tags() {
    let soup = parse_select("", "", "<option selected>A<option>B");

    assert_eq!(selected_content(&soup), "A");
}

#[test]
fn test_selected_content_takes_a_first_option_only_in_a_drop_down() {
    for (size, expected) in [
        ("0", "A"),
        ("1", "A"),
        ("x", "A"),
        ("-4", "A"),
        ("2", ""),
        (" +4px", ""),
        ("99999999999999999999", ""),
    ] {
        let soup = parse_select(&format!(" size='{size}'"), "", "<option>A<option>B");

        assert_eq!(selected_content(&soup), expected, "{size}");
    }
}

#[test]
fn test_selected_content_is_emptied_without_a_selected_option() {
    for (attributes, options) in [("", ""), (" size=4", "<option>A"), ("", "<option disabled>A")] {
        let soup = parse_select(attributes, "<b>old</b>", options);

        assert_eq!(selected_content(&soup), "", "{attributes} {options}");
        assert!(soup.find("b").unwrap().is_none(), "{attributes} {options}");
    }
}

#[test]
fn test_selected_content_leaves_out_scripts_and_embedded_content() {
    let option = "<option><b>B<script>1</script><template><iframe></iframe><i>t</i></template></\
                  b><svg><script>2</script><g></g></svg><embed><object><p>o</p></object><iframe></\
                  iframe>";
    let soup = parse_select("", "", option);

    assert_eq!(selected_content(&soup), "<b>B<template><i>t</i></template></b><svg><g></g></svg>");
    let original = soup.find("option").unwrap().unwrap().inner_html();
    for name in ["<script>1", "<script>2", "<embed", "<object>", "<iframe>"] {
        assert!(original.contains(name), "{name}: {original}");
    }
}

#[test]
fn test_selected_content_copy_past_max_depth_is_not_made() {
    let html = "<select><button><selectedcontent></selectedcontent></button><option><b><i>x</i></\
                b></option></select>";
    let parse = |html: &str, max_depth| {
        let config = crate::SoupConfig::builder().max_depth(max_depth).build();
        crate::Soup::parse_with_config(html, config)
    };
    let limit = (1..20)
        .find(|&limit| parse(&html.replace("selectedcontent", "span"), limit).is_ok())
        .expect("a small limit suffices");

    for (max_depth, expected) in [(limit, ""), (limit + 1, "<b><i>x</i></b>")] {
        let soup = parse(html, max_depth).expect("the copy never fails the parse");

        assert_eq!(selected_content(&soup), expected, "{max_depth}");
    }
}
