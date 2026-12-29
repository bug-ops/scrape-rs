//! Holdout acceptance tests for #454 and #456.

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use scrape_core::{Soup, StreamingConfig, StreamingSoup, streaming::MemoryLimitAction};

fn calls(config: StreamingConfig, selector: &str, html: &str) -> usize {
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
    processor.end().expect("end");
    calls.load(Ordering::Relaxed)
}

#[test]
fn test_class_selector_and_nesting_fit_a_4096_byte_limit() {
    let nested = format!("{}{}", "<div>".repeat(9), "</div>".repeat(9));
    for action in [MemoryLimitAction::Fail, MemoryLimitAction::PassThrough] {
        let config = || StreamingConfig::new().max_memory(4096).on_memory_limit(action);

        assert_eq!(calls(config(), ".x", "<a class=x></a>"), 1);
        assert_eq!(calls(config(), "div", &nested), 9);
    }
}

#[test]
fn test_nul_in_class_and_id_agrees_with_soup() {
    let html = "<p class=\"a\0b\" id=\"c\0d\">t</p><p class=ab id=cd>u</p>";
    for selector in [r".a\FFFD b", r"#c\FFFD d", r#"[class~="a\FFFD b"]"#, r#"[id|="c\FFFD d"]"#] {
        let expected = Soup::parse(html).find_all(selector).expect("selector").len();

        assert_eq!(calls(StreamingConfig::new(), selector, html), expected, "{selector}");
    }
}
