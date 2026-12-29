//! Holdout acceptance tests (core): #342, #351, #374, #375, #376, #386, #387,
//! #404, #405, #411, #412, #413.

use scrape_core::{CompiledSelector, Soup, Tag, explain};

fn texts(tags: &[Tag<'_>]) -> Vec<String> {
    tags.iter().map(Tag::text).collect()
}

#[test]
fn test_find_all_counting_pseudo_classes_across_several_parents() {
    let soup = Soup::parse(
        "<ul><li>1</li><li>2</li></ul><ul><li>3</li><li>4</li><li>5</li></ul><ol><li>6</li></ol>",
    );
    let cases: &[(&str, &[&str])] = &[
        ("li:nth-child(2)", &["2", "4"]),
        ("li:nth-last-child(2)", &["1", "4"]),
        ("li:only-child", &["6"]),
        ("ul:nth-of-type(2) li:nth-of-type(3)", &["5"]),
        ("li:not(:nth-child(1))", &["2", "4", "5"]),
    ];

    for (selector, expected) in cases {
        assert_eq!(texts(&soup.find_all(selector).expect("valid")), *expected, "{selector}");
    }
}

#[test]
fn test_scope_in_a_list_and_with_siblings() {
    let soup = Soup::parse("<div id=r><b>1</b><i>2</i><p><b>3</b></p></div><b>4</b>");
    let div = soup.find("#r").expect("valid").expect("div");

    assert_eq!(texts(&div.find_all(":scope > b, :scope > i").expect("valid")), ["1", "2"]);
    assert_eq!(texts(&div.find_all(":scope > b + i").expect("valid")), ["2"]);
    assert_eq!(div.find_all(":scope").expect("valid"), []);
}

#[test]
fn test_compiled_id_lookup_with_duplicates_inside_a_subtree() {
    let soup = Soup::parse("<p id=a>0</p><div><p id=a>1</p><p id=a>2</p></div>");
    let div = soup.find("div").expect("valid").expect("div");
    let id = CompiledSelector::compile("#a").expect("valid");

    assert_eq!(texts(&soup.select_compiled(&id)), ["0", "1", "2"]);
    assert_eq!(texts(&div.select_compiled(&id)), ["1", "2"]);
    assert_eq!(div.find_compiled(&id).map(|t| t.text()), Some("1".into()));
}

#[test]
fn test_explain_specificity_of_nested_arguments_and_attribute_lists() {
    let cases =
        [(":not(.a)", (0, 1, 0)), ("p:not(#a):last-child", (1, 1, 1)), ("a, a[x][y]", (0, 2, 1))];

    for (selector, expected) in cases {
        let s = explain(selector).expect("valid").specificity;
        assert_eq!((s.ids, s.classes, s.elements), expected, "{selector}");
    }
}

#[test]
fn test_invalid_selector_position_of_other_mistakes() {
    let soup = Soup::parse("<p>x</p>");

    for selector in ["p >", "..a", "a[href=", "p:nope", ""] {
        let error = soup.find_all(selector).expect_err(selector);

        assert_eq!(error.line(), Some(1), "{selector}");
        assert!(error.column().is_some_and(|c| c >= 1), "{selector}");
        assert!(error.to_string().starts_with("invalid selector at line 1, column "), "{error}");
    }
}

#[test]
fn test_outer_html_raw_text_is_stable_over_round_trips() {
    let source = "<body><noscript><p>a&amp;b</p></noscript></body>";
    let mut html = Soup::parse(source).to_html();

    for _ in 0..3 {
        assert!(html.contains("<noscript><p>a&amp;b</p></noscript>"), "{html}");
        html = Soup::parse(&html).to_html();
    }
}

#[test]
fn test_namespaced_attributes_in_mathml_and_other_prefixes() {
    let soup = Soup::parse(r#"<math><mi xlink:title="t" xml:space="preserve">x</mi></math>"#);
    let mi = soup.find("mi").expect("valid").expect("mi");

    assert_eq!(mi.get("xlink:title"), Some("t"));
    assert_eq!(mi.get("xml:space"), Some("preserve"));
}

#[test]
fn test_title_is_the_first_html_title() {
    let soup = Soup::parse("<math><title>m</title></math><title>A</title><title>B</title>");

    assert_eq!(soup.title(), Some("A".into()));
}

#[cfg(feature = "streaming")]
#[test]
fn test_streaming_attribute_references_match_the_dom() {
    use std::sync::{Arc, Mutex};

    let html = r#"<a x="&notin; &notit; &#0; &#x80; &amp=1 &unknown; &&amp;">l</a>"#;
    let dom = Soup::parse(html);
    let expected = dom.find("a").expect("valid").expect("a").get("x").map(str::to_string);
    let seen = Arc::new(Mutex::new(None));
    let sink = Arc::clone(&seen);
    let mut streaming = scrape_core::StreamingSoup::new();
    streaming
        .on_element("a", move |el| {
            *sink.lock().expect("lock") = el.get_attribute("x");
            Ok(())
        })
        .expect("selector");
    let mut processor = streaming.start();
    processor.write(html.as_bytes()).expect("write");
    processor.end().expect("end");

    assert_eq!(*seen.lock().expect("lock"), expected);
}

#[test]
fn test_merged_html_attributes_follow_the_first_ones() {
    let soup = Soup::parse("<html q=1 c=2><body></body><html k=3 c=4>");

    assert!(soup.to_html().starts_with(r#"<html q="1" c="2" k="3">"#), "{}", soup.to_html());
}

#[cfg(feature = "streaming")]
#[test]
fn test_streaming_rewrite_escapes_and_end_tags_of_mixed_nesting() {
    use std::sync::{Arc, Mutex};

    let output = Arc::new(Mutex::new(Vec::new()));
    let ends = Arc::new(Mutex::new(Vec::new()));
    let (sink, seen) = (Arc::clone(&output), Arc::clone(&ends));
    let mut streaming = scrape_core::StreamingSoup::new();
    streaming.on_element("a", |el| el.set_attribute("data-x", "&#38;lt;")).expect("selector");
    streaming
        .on_end_tag("p", move |end| {
            seen.lock().expect("lock").push(end.tag_name().to_owned());
            Ok(())
        })
        .expect("selector");
    let mut processor = streaming
        .start_with_output(move |bytes| sink.lock().expect("lock").extend_from_slice(bytes));
    processor.write(b"<div><p><a>1</a></div><p>2</p><p>3").expect("write");
    processor.end().expect("end");

    let written = String::from_utf8(output.lock().expect("lock").clone()).expect("utf-8");
    assert!(written.contains(r#"data-x="&amp;#38;lt;""#), "{written}");
    assert_eq!(*ends.lock().expect("lock"), ["p"]);
}
