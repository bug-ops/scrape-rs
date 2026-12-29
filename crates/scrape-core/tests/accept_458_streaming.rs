//! Acceptance tests for #458: the end tag view of the streaming parser.

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::sync::{Arc, Mutex};

use scrape_core::{ContentType, StreamingSoup};

fn rewrite(streaming: StreamingSoup, html: &str) -> String {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut processor = streaming
        .start_with_output(move |bytes| sink.lock().expect("lock").extend_from_slice(bytes));
    processor.write(html.as_bytes()).expect("write");
    processor.end().expect("end");
    let bytes = output.lock().expect("lock").clone();
    String::from_utf8(bytes).expect("utf-8")
}

#[test]
fn test_on_end_tag_inserts_before_and_after_in_order() {
    let mut streaming = StreamingSoup::new();
    streaming
        .on_end_tag("div", |end| {
            assert_eq!(end.tag_name(), "div");
            end.before("<i>1</i>", ContentType::Html);
            end.before("<2>", ContentType::Text);
            end.after("first", ContentType::Text);
            end.after("<closer>", ContentType::Html);
            Ok(())
        })
        .expect("selector");

    assert_eq!(rewrite(streaming, "<DIV>x</DIV>y"), "<DIV>x<i>1</i>&lt;2&gt;</DIV><closer>firsty");
}
