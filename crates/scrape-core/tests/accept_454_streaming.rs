//! Acceptance tests for #454 and #456.

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use scrape_core::{Soup, StreamingConfig, StreamingSoup, streaming::MemoryLimitAction};

/// Runs `selector` over `html` and returns the handler calls and whether the stream passed through.
fn stream(config: StreamingConfig, selector: &str, html: &str) -> (usize, bool) {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&calls);
    let mut streaming = StreamingSoup::with_config(config);
    streaming
        .on_element(selector, move |_| {
            seen.fetch_add(1, Ordering::Relaxed);
            Ok(())
        })
        .expect("selector");
    let mut processor = streaming.start();
    processor.write(html.as_bytes()).expect("write");
    let passed_through = processor.end().expect("end").stats().passed_through;
    (calls.load(Ordering::Relaxed), passed_through)
}

#[test]
fn test_small_document_fits_a_limit_at_or_below_the_parsing_buffer() {
    for max_memory in [4096, 8192, 8300] {
        for action in [MemoryLimitAction::Fail, MemoryLimitAction::PassThrough] {
            let config = StreamingConfig::new().max_memory(max_memory).on_memory_limit(action);

            assert_eq!(stream(config, "a", "<a></a>"), (1, false), "{max_memory} {action:?}");
        }
    }
}

const NUL_DOCUMENT: &str = "<p title=\"x\0y\">t</p>";

fn assert_stream_matches_soup(selector: &str, html: &str) {
    let expected = Soup::parse(html).find_all(selector).expect("selector").len();

    let (calls, _) = stream(StreamingConfig::new(), selector, html);

    assert_eq!(calls, expected, "{selector} on {html:?}");
}

#[test]
fn test_raw_nul_in_a_value_is_matched_as_replacement_character() {
    assert_eq!(stream(StreamingConfig::new(), r#"p[title="x\FFFD y"]"#, NUL_DOCUMENT).0, 1);
}

#[test]
fn test_value_operators_with_replacement_character_agree_with_soup() {
    let documents = [
        NUL_DOCUMENT,
        "<p title=\"x\u{FFFD}y\">t</p>",
        "<p title=xy>t</p>",
        "<p>t</p>",
        "<p title=\"X\0Y\">t</p>",
    ];
    for selector in [
        r#"p[title="x\FFFD y"]"#,
        r#"p[title^="x\FFFD "]"#,
        r#"p[title$="\FFFD y"]"#,
        r#"p[title*="\0 "]"#,
        r#"p[title="x\FFFD y" i]"#,
        r#"p:not([title="x\FFFD y"])"#,
    ] {
        for html in documents {
            assert_stream_matches_soup(selector, html);
        }
    }
}

/// A mixed-case attribute name is another selector component than a lowercase one.
#[test]
fn test_mixed_case_attribute_name_compares_the_decoded_value() {
    for (selector, html) in [
        (r#"p[Title="x\FFFD y"]"#, NUL_DOCUMENT),
        (r#"p[Title="a&b"]"#, "<p title=\"a&amp;b\">t</p>"),
    ] {
        assert_eq!(stream(StreamingConfig::new(), selector, html).0, 1, "{selector}");
    }
}
