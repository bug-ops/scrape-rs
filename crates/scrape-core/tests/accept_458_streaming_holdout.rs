//! Holdout acceptance tests for #458.

#![cfg(feature = "streaming")]

use std::sync::{Arc, Mutex};

use scrape_core::{ContentType, StreamingSoup};

#[test]
fn test_on_end_tag_skips_void_and_implicitly_closed_elements() {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut streaming = StreamingSoup::new();
    streaming
        .on_end_tag(".k", |end| {
            end.before("!", ContentType::Text);
            Ok(())
        })
        .expect("selector");
    let mut processor = streaming
        .start_with_output(move |bytes| sink.lock().expect("lock").extend_from_slice(bytes));

    processor.write(b"<br class=k><ul><li class=k>a</ul><b class=k>b</b><b>c</b>").expect("write");
    processor.end().expect("end");

    assert_eq!(
        output.lock().expect("lock").as_slice(),
        b"<br class=k><ul><li class=k>a</ul><b class=k>b!</b><b>c</b>"
    );
}
