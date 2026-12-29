//! Holdout acceptance tests for the #447 batch.

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{
    assert_matches,
    sync::{Arc, Mutex},
};

use scrape_core::{Error, Soup, StreamingConfig, StreamingSoup};

fn texts(selector: &str, html: &str) -> String {
    let out = Arc::new(Mutex::new(String::new()));
    let sink = Arc::clone(&out);
    let mut streaming = StreamingSoup::new();
    streaming
        .on_text(selector, move |text| {
            sink.lock().expect("lock").push_str(text);
            Ok(())
        })
        .expect("selector");
    let mut processor = streaming.start();
    html.as_bytes().chunks(3).try_for_each(|c| processor.write(c)).expect("write");
    processor.end().expect("end");
    out.lock().expect("lock").clone()
}

#[test]
fn test_on_text_delivers_unverified_descendant_of_verified_ancestor() {
    let html = r#"<div title="a&amp;">o<div title="x&amp;y">i</div>t</div>after"#;
    assert_eq!(texts(r#"[title="a&"]"#, html), "oit");
}

#[test]
fn test_on_element_list_member_keeps_its_type() {
    let html = r#"<a title="&#88;">1</a><b class="&#88;">2</b>"#;
    assert_eq!(texts(r#"a[title="X"], b.X"#, html), "12");
    assert_eq!(texts(r#"b[title="X"], a.X"#, html), "");
}

#[test]
fn test_on_element_adjacent_and_general_sibling_selectors_are_rejected() {
    for selector in ["a + b", "a ~ b", "p:last-child", "p:only-of-type", "div:empty"] {
        let result = StreamingSoup::new().on_element(selector, |_| Ok(())).map(|_| ());
        assert_matches!(result, Err(Error::Streaming(_)), "{selector}");
    }
}

#[test]
fn test_type_less_selector_on_large_attribute_hits_documented_memory_limit() {
    let mut streaming = StreamingSoup::with_config(StreamingConfig::new().max_memory(64 * 1024));
    streaming.on_element("a.row", |_| Ok(())).expect("selector");
    let mut processor = streaming.start();
    let html = format!(r#"<a title="{}">x</a>"#, "A".repeat(200_000));
    let result = html.as_bytes().chunks(4096).try_for_each(|c| processor.write(c));
    assert_matches!(result, Err(Error::StreamingMemoryLimit { .. }));
}

#[test]
fn test_get_and_has_attr_ignore_name_case_for_html_only() {
    let soup = Soup::parse(r#"<div ID="x" Data-K="1"></div><svg viewBox="0"></svg>"#);
    let div = soup.find("[ID]").expect("selector").expect("div");
    assert_eq!(div.get("ID"), Some("x"));
    assert!(div.has_attr("DATA-K"));
    let svg = soup.find("svg").expect("selector").expect("svg");
    assert_eq!(svg.get("viewBox"), Some("0"));
    assert_eq!(svg.get("viewbox"), None);
}

#[test]
fn test_selector_error_span_for_offending_token() {
    for (selector, start, end) in [
        ("ul li:nth-child(2) a::after", 22, 27),
        ("p:not(b:hover) q", 8, 13),
        ("p:nth-child(2x) a", 2, 15),
        ("li..x", 3, 4),
    ] {
        let error = Soup::parse("").find_all(selector).expect_err(selector);
        let span = error.span().expect("span");
        assert_eq!((span.start.offset, span.end.offset), (start, end), "{selector}");
    }
}

#[test]
fn test_selector_error_columns_count_utf16_units() {
    let error = Soup::parse("").find_all("\u{1F600}:hover").expect_err("unsupported");
    let span = error.span().expect("span");
    assert_eq!((span.start.offset, span.start.column), (5, 4));
}

#[test]
fn test_selectedcontent_clones_option_elements() {
    let soup = Soup::parse(
        "<select><button><selectedcontent></selectedcontent></button><option \
         selected><b>x</b>y</option></select>",
    );
    let html = soup.find("selectedcontent").expect("selector").expect("tag").inner_html();
    assert_eq!(html, "<b>x</b>y");
}

#[test]
fn test_pass_through_does_not_run_handlers_after_the_limit() {
    let calls = Arc::new(Mutex::new(0));
    let sink = Arc::clone(&calls);
    let output = Arc::new(Mutex::new(Vec::new()));
    let out = Arc::clone(&output);
    let mut streaming = StreamingSoup::with_config(
        StreamingConfig::new()
            .max_memory(1024)
            .on_memory_limit(scrape_core::streaming::MemoryLimitAction::PassThrough),
    );
    streaming
        .on_element("a", move |_| {
            *sink.lock().expect("lock") += 1;
            Ok(())
        })
        .expect("selector");
    let mut processor =
        streaming.start_with_output(move |b| out.lock().expect("lock").extend_from_slice(b));
    let head = format!("<a></a><a title=\"{}", "x".repeat(3000));
    head.as_bytes().chunks(64).try_for_each(|c| processor.write(c)).expect("write");
    let seen = *calls.lock().expect("lock");
    processor.write(b"\"></a><a></a>").expect("write");
    processor.end().expect("end");

    assert_eq!(*calls.lock().expect("lock"), seen);
    assert_eq!(*output.lock().expect("lock"), format!("{head}\"></a><a></a>").into_bytes());
}

#[test]
fn test_stream_label_applies_to_text_and_is_ignored_after_byte_order_mark() {
    let out = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&out);
    let mut streaming = StreamingSoup::with_config(StreamingConfig::new().encoding("windows-1251"));
    streaming
        .on_element("p", move |el| {
            sink.lock().expect("lock").push(el.get_attribute("title"));
            Ok(())
        })
        .expect("selector");
    let mut processor = streaming.start();
    processor.write(b"\xef\xbb").expect("write");
    processor.write(b"\xbf").expect("write");
    processor.write("<p title=\"\u{f1}\">".as_bytes()).expect("write");
    processor.end().expect("end");

    assert_eq!(*out.lock().expect("lock"), [Some("\u{f1}".to_owned())]);
}

#[cfg(feature = "xml")]
mod xml_holdout {
    use scrape_core::{Soup, SoupConfig};

    #[test]
    fn test_svg_and_namespaced_feed_keep_names() {
        let input = r#"<svg xmlns="urn:s" viewBox="0"><linearGradient/></svg>"#;
        let soup = Soup::parse_xml(input, SoupConfig::default()).expect("parse");
        assert_eq!(
            soup.to_html(),
            r#"<svg xmlns="urn:s" viewBox="0"><linearGradient></linearGradient></svg>"#
        );
        let names = soup.find_all("lineargradient").expect("selector");
        assert_eq!(names.len(), 1, "selectors ignore ASCII case");
    }

    #[test]
    fn test_many_duplicate_attributes_parse_in_linear_time() {
        let attributes: String =
            (0..100_000).map(|i| format!(" a{i}=\"\"")).collect::<Vec<_>>().concat();
        let started = std::time::Instant::now();
        Soup::parse_xml(&format!("<r{attributes}/>"), SoupConfig::default()).expect("parse");
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn test_blank_input_behaves_as_in_parse() {
        let soup = Soup::parse_xml("  \n", SoupConfig::default());
        let html = Soup::parse_with_config("  \n", SoupConfig::default());
        assert_eq!(soup.is_ok(), html.is_ok());
    }
}
