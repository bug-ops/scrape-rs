//! Acceptance tests for #359: the streaming parser has a finite memory limit.

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]
use std::assert_matches;

use scrape_core::{Error, StreamingConfig, StreamingSoup, state};

const LIMIT: usize = 64 * 1024;

fn limited() -> StreamingConfig {
    StreamingConfig::new().max_memory(LIMIT)
}

/// `lol_html` holds an unfinished tag across chunks only while a handler is registered.
fn start(config: StreamingConfig) -> StreamingSoup<state::Processing> {
    let mut soup = StreamingSoup::with_config(config);
    soup.on_element("a", |_| Ok(())).expect("selector");
    soup.start()
}

fn feed(config: StreamingConfig, chunks: impl IntoIterator<Item = String>) -> Result<(), Error> {
    let mut processor = start(config);
    for chunk in chunks {
        processor.write(chunk.as_bytes())?;
    }
    processor.end()?;
    Ok(())
}

fn unterminated_tag() -> impl Iterator<Item = String> {
    std::iter::once("<a title=\"".to_owned())
        .chain(std::iter::repeat_with(|| "x".repeat(4096)).take(64))
}

#[test]
fn test_default_limit_is_64_mib() {
    assert_eq!(StreamingConfig::default().max_memory, 64 * 1024 * 1024);
}

#[test]
fn test_unterminated_tag_over_the_limit_is_reported_with_the_limit() {
    let error = feed(limited(), unterminated_tag()).expect_err("limit");

    assert_matches!(error, Error::StreamingMemoryLimit { max_memory: LIMIT }, "{error:?}");
}

#[test]
fn test_writes_after_the_limit_are_invalid_state() {
    let mut processor = start(limited());
    let failed = unterminated_tag().any(|chunk| processor.write(chunk.as_bytes()).is_err());
    assert!(failed);

    let error = processor.write(b"<p></p>").expect_err("unusable");

    assert_matches!(error, Error::InvalidStreamingState { .. }, "{error:?}");
}

#[test]
fn test_closed_elements_do_not_count_against_the_limit() {
    feed(limited(), std::iter::repeat_with(|| "<li>x</li>".to_owned()).take(20_000))
        .expect("closed elements");
}
