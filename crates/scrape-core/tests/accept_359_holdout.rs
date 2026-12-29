//! Holdout acceptance tests for #359.

#![cfg(feature = "streaming")]
use std::assert_matches;

use scrape_core::{Error, StreamingConfig, StreamingSoup};

#[test]
fn test_elements_without_end_tags_count_against_the_limit() {
    let mut processor =
        StreamingSoup::with_config(StreamingConfig::new().max_memory(64 * 1024)).start();

    let error = (0..20_000).find_map(|_| processor.write(b"<li>x").err()).expect("limit");

    assert_matches!(error, Error::StreamingMemoryLimit { .. }, "{error:?}");
}

#[test]
fn test_limit_smaller_than_the_preallocation_does_not_panic() {
    for max_memory in [0, 1, 100] {
        let mut processor =
            StreamingSoup::with_config(StreamingConfig::new().max_memory(max_memory)).start();
        if processor.write(b"<a href=\"/a-rather-long-value\">").is_ok() {
            let _ = processor.end();
        }
    }
}
