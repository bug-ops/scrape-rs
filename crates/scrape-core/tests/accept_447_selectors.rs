//! Acceptance tests for #443 (decoded values) and #444 (tree-dependent selectors).

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{
    assert_matches,
    sync::{Arc, Mutex},
};

use scrape_core::{Error, Soup, StreamingConfig, StreamingSoup};

type Ids = Arc<Mutex<Vec<String>>>;

fn recorded(ids: &Ids) -> Vec<String> {
    ids.lock().expect("lock").clone()
}

fn streamed_ids(selector: &str, html: &str) -> Vec<String> {
    let ids = Ids::default();
    let sink = Arc::clone(&ids);
    let mut streaming = StreamingSoup::new();
    streaming
        .on_element(selector, move |el| {
            sink.lock().expect("lock").push(el.get_attribute("id").unwrap_or_default());
            Ok(())
        })
        .expect("selector is supported");
    let mut processor = streaming.start();
    processor.write(html.as_bytes()).expect("write");
    processor.end().expect("end");
    recorded(&ids)
}

fn dom_ids(selector: &str, html: &str) -> Vec<String> {
    Soup::parse(html)
        .select(selector)
        .expect("selector")
        .iter()
        .map(|tag| tag.get("id").unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn test_on_element_attribute_selector_compares_decoded_value() {
    let html = r#"<a id="1" title="A &amp; B">x</a>"#;
    assert_eq!(streamed_ids(r#"[title="A & B"]"#, html), ["1"]);
    assert_eq!(streamed_ids(r#"a[title="A & B"]"#, html), ["1"]);
}

#[test]
fn test_on_element_escaped_operand_does_not_match() {
    let html = r#"<a id="1" title="A &amp; B">x</a>"#;
    assert_eq!(streamed_ids(r#"[title="A &amp; B"]"#, html).len(), 0);
}

#[test]
fn test_on_element_negated_attribute_follows_decoded_value() {
    let html = r#"<a id="1" title="A &amp; B">x</a><a id="2" title="C">y</a>"#;
    assert_eq!(streamed_ids(r#"a:not([title="A & B"])"#, html), ["2"]);
}

#[test]
fn test_on_element_class_and_id_selectors_decode_references() {
    let html = r#"<p id="m&#97;in" class="it&#101;m">x</p>"#;
    for selector in ["p.item", "p#main", ".item", "#main"] {
        assert_eq!(streamed_ids(selector, html), ["main"], "{selector}");
    }
}

#[test]
fn test_on_element_matches_soup_select_on_encoded_values() {
    let html = concat!(
        r#"<a id="1" href="/?a=1&amp;b=2" class="x&#32;y">1</a>"#,
        r#"<a id="2" href="/?a=1&b=2" class="y">2</a>"#,
        r#"<a id="3" href="&#47;p" title="1&#13;2">3</a>"#,
        r#"<div id="4" class="c&#x37;" data-v="&lt;tag&gt;">4</div>"#,
        r#"<a id="5" href="nul&#0;x" lang="&#101;n-US">5</a>"#,
    );
    for selector in [
        r#"a[href="/?a=1&b=2"]"#,
        r#"a[href^="/"]"#,
        r#"a[href$="=2"]"#,
        r#"[href*="&b"]"#,
        "a.x",
        ".y",
        "div.c7",
        r#"div[data-v="<tag>"]"#,
        r#"[lang|="en"]"#,
        r#"[title~="1"]"#,
        "a:not(.x)",
        r#"a.x[href="/?a=1&b=2"], div.c7"#,
        r#"a[href="/?a=1&b=2""#,
    ] {
        assert_eq!(streamed_ids(selector, html), dom_ids(selector, html), "{selector}");
    }
}

#[test]
fn test_on_text_skips_unverified_element() {
    let texts = Ids::default();
    let sink = Arc::clone(&texts);
    let mut streaming = StreamingSoup::new();
    streaming
        .on_text(r#"p[title="A & B"]"#, move |text| {
            sink.lock().expect("lock").push(text.to_owned());
            Ok(())
        })
        .expect("selector");
    let mut processor = streaming.start();
    processor
        .write(br#"<p title="A &amp;amp; B">no</p><p title="A &amp; B">yes</p><p title="Z&amp;">no</p>"#)
        .expect("write");
    processor.end().expect("end");

    assert_eq!(recorded(&texts).concat(), "yes");
}

#[test]
fn test_on_end_tag_runs_only_for_verified_elements() {
    let names = Ids::default();
    let sink = Arc::clone(&names);
    let mut streaming = StreamingSoup::new();
    streaming
        .on_end_tag(r#"[title="A & B"]"#, move |end| {
            sink.lock().expect("lock").push(end.tag_name().to_owned());
            Ok(())
        })
        .expect("selector");
    let mut processor = streaming.start();
    processor.write(br#"<i title="A &amp;amp; B">n</i><b title="A &amp; B">y</b>"#).expect("write");
    processor.end().expect("end");

    assert_eq!(recorded(&names), ["b"]);
}

#[test]
fn test_earlier_handler_edit_does_not_change_verdict() {
    let ids = Ids::default();
    let sink = Arc::clone(&ids);
    let mut streaming = StreamingSoup::new();
    streaming.on_element("a", |el| el.set_attribute("title", "other")).expect("selector");
    streaming
        .on_element(r#"a[title="A & B"]"#, move |_| {
            sink.lock().expect("lock").push("hit".to_owned());
            Ok(())
        })
        .expect("selector");
    let mut processor = streaming.start();
    processor.write(br#"<a title="A &amp; B">x</a>"#).expect("write");
    processor.end().expect("end");

    assert_eq!(recorded(&ids), ["hit"]);
}

#[test]
fn test_attribute_selectors_keep_memory_bounded_for_other_elements() {
    let image = format!(r#"<img src="data:image/png;base64,{}">"#, "A".repeat(200_000));
    for selector in ["p.item", "p#main", "div.c7", r#"a[href^="/"]"#] {
        let mut streaming =
            StreamingSoup::with_config(StreamingConfig::new().max_memory(64 * 1024));
        streaming.on_element(selector, |_| Ok(())).expect("selector");
        let mut processor = streaming.start();
        image
            .as_bytes()
            .chunks(4096)
            .try_for_each(|chunk| processor.write(chunk))
            .unwrap_or_else(|e| panic!("{selector}: {e}"));
        processor.end().expect("end");
    }
}

const TREE_DEPENDENT: &[&str] = &[
    "div p",
    "a > b",
    "li:first-child",
    "li:nth-child(2)",
    "li:not(:last-child)",
    "a, div p",
    "li:first-child, b",
];

#[test]
fn test_on_element_rejects_tree_dependent_selector() {
    for selector in TREE_DEPENDENT {
        let result = StreamingSoup::new().on_element(selector, |_| Ok(())).map(|_| ());
        assert_matches!(result, Err(Error::Streaming(_)), "{selector}");
    }
}

#[test]
fn test_on_text_and_on_end_tag_reject_tree_dependent_selector() {
    for selector in TREE_DEPENDENT {
        let text = StreamingSoup::new().on_text(selector, |_| Ok(())).map(|_| ());
        assert_matches!(text, Err(Error::Streaming(_)), "on_text {selector}");
        let end = StreamingSoup::new().on_end_tag(selector, |_| Ok(())).map(|_| ());
        assert_matches!(end, Err(Error::Streaming(_)), "on_end_tag {selector}");
    }
}

#[test]
fn test_compound_selectors_stay_supported() {
    let html = r#"<a id="1" class="x" href="/">a</a><b id="2" class="y">b</b>"#;
    assert_eq!(streamed_ids("a.x[href]", html), ["1"]);
    assert_eq!(streamed_ids(":not(.y)", html), ["1"]);
    assert_eq!(streamed_ids("a, b", html), ["1", "2"]);
}
