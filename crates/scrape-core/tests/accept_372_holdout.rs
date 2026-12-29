//! Holdout acceptance tests for #372 in core.

#![cfg(feature = "streaming")]
use std::{assert_matches, error::Error as _};

use scrape_core::{Error, StreamingSoup};

#[test]
fn test_invalid_attribute_name_on_a_detached_element_is_a_streaming_error() {
    let mut soup = StreamingSoup::new();
    soup.on_element("a", |el| {
        let mut copy = el.detach();
        copy.set_attribute("a b", "v")?;
        el.apply(copy)
    })
    .expect("selector");
    let mut processor = soup.start();

    let error = processor.write(b"<a></a>").expect_err("invalid name");

    assert_matches!(error, Error::Streaming(_), "{error:?}");
    assert!(error.source().is_some());
}
