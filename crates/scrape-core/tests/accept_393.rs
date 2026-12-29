//! Acceptance tests for #393: streaming errors keep their cause and name the failing part.

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{assert_matches, error::Error as _};

use scrape_core::{Error, StreamingConfig, StreamingSoup};

fn assert_streaming_with_cause(error: &Error) {
    assert_matches!(error, Error::Streaming(_), "{error:?}");
    let failure = error.source().expect("streaming failure");
    assert!(failure.source().is_some(), "cause of {failure} is lost");
}

#[test]
fn test_selector_errors_keep_their_cause() {
    let element = StreamingSoup::new().on_element("div[", |_| Ok(())).err().expect("error");
    let text = StreamingSoup::new().on_text("div[", |_| Ok(())).err().expect("error");
    let end = StreamingSoup::new().on_end_tag("div[", |_| Ok(())).err().expect("error");

    for error in [element, text, end] {
        assert_streaming_with_cause(&error);
    }
}

#[test]
fn test_rejected_attribute_name_is_not_a_handler_error() {
    let mut soup = StreamingSoup::new();
    soup.on_element("a", |el| el.set_attribute("a b", "v")).expect("selector");
    let mut processor = soup.start();

    let error = processor.write(b"<a>x</a>").expect_err("error");

    assert_matches!(error, Error::Streaming(_), "{error:?}");
    assert!(error.source().is_some());
}

#[test]
fn test_parser_failure_is_not_a_handler_error() {
    let mut soup = StreamingSoup::with_config(StreamingConfig::new().strict_mode(true));
    soup.on_element("a", |_| Ok(())).expect("selector");
    let mut processor = soup.start();

    let error = processor.write(b"<select><xmp><a></a></xmp></select>").expect_err("ambiguity");

    assert_streaming_with_cause(&error);
}
