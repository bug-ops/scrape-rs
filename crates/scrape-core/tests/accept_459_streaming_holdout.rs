//! Holdout acceptance tests for #459.

#![cfg(feature = "streaming")]

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use scrape_core::{StreamingConfig, StreamingSoup, streaming::MemoryLimitAction};

#[test]
fn test_no_other_handler_runs_after_the_switch() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&calls);
    let ended = Arc::clone(&calls);
    let mut streaming = StreamingSoup::with_config(
        StreamingConfig::new().max_memory(4096).on_memory_limit(MemoryLimitAction::PassThrough),
    );
    streaming
        .on_element("a", move |_| {
            seen.fetch_add(1, Ordering::Relaxed);
            Ok(())
        })
        .expect("selector");
    streaming.on_document_end(move |_| {
        ended.fetch_add(100, Ordering::Relaxed);
        Ok(())
    });
    streaming.on_pass_through(|_| Ok(()));
    let mut processor = streaming.start();

    // Cut at 3/4: a tag split across writes is held whole, and only held bytes count.
    let tag = format!("<a title='{}'>", "y".repeat(8192));
    let (head, tail) = tag.as_bytes().split_at(tag.len() * 3 / 4);
    processor.write(head).expect("write");
    processor.write(tail).expect("write");
    processor.write(b"<a></a>").expect("write");
    processor.end().expect("end");

    assert_eq!(calls.load(Ordering::Relaxed), 0);
}
