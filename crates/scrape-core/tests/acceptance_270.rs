//! Acceptance tests for #270: one persistent streaming rewriter with every handler wired.

#![cfg(feature = "streaming")]

use std::sync::{Arc, Mutex};

use scrape_core::{Error, StreamingSoup, state};

type Log = Arc<Mutex<Vec<String>>>;

fn log() -> (Log, Log) {
    let log = Log::default();
    (Arc::clone(&log), log)
}

fn entries(log: &Log) -> Vec<String> {
    let Ok(guard) = log.lock() else { panic!("poisoned log") };
    guard.clone()
}

#[test]
fn test_on_element_tag_split_across_chunks_fires_once() {
    let (seen, sink) = log();
    let mut streaming = StreamingSoup::new();
    streaming
        .on_element("div.a", move |el| {
            sink.lock().unwrap().push(el.tag_name());
            Ok(())
        })
        .unwrap();

    let mut processor = streaming.start();
    processor.write(b"<di").unwrap();
    processor.write(b"v class=a>x</div>").unwrap();
    let finished = processor.end().unwrap();

    assert_eq!(entries(&seen), ["div"]);
    assert_eq!(finished.stats().elements_count, 1);
    assert_eq!(finished.stats().bytes_processed, 20);
}

#[test]
fn test_on_text_receives_matching_text_across_chunks() {
    let (seen, sink) = log();
    let mut streaming = StreamingSoup::new();
    streaming
        .on_text("p", move |text| {
            sink.lock().unwrap().push(text.to_string());
            Ok(())
        })
        .unwrap();

    let mut processor = streaming.start();
    processor.write(b"<i>skip</i><p>hello ").unwrap();
    processor.write(b"world</p>").unwrap();
    let finished = processor.end().unwrap();

    assert_eq!(entries(&seen).concat(), "hello world");
    assert_eq!(finished.stats().text_nodes_count, 1);
}

#[test]
fn test_on_end_tag_fires_for_matching_elements_only() {
    let (seen, sink) = log();
    let mut streaming = StreamingSoup::new();
    streaming
        .on_end_tag("div", move |name| {
            sink.lock().unwrap().push(name.to_string());
            Ok(())
        })
        .unwrap();

    let mut processor = streaming.start();
    processor.write(b"<div><span></span></di").unwrap();
    processor.write(b"v>").unwrap();
    processor.end().unwrap();

    assert_eq!(entries(&seen), ["div"]);
}

#[test]
fn test_write_handler_error_is_returned_unchanged_and_poisons_the_stream() {
    let mut streaming = StreamingSoup::new();
    streaming.on_element("p", |_| Err(Error::not_found("from handler"))).unwrap();
    let mut processor = streaming.start();

    let error = processor.write(b"<p></p>").unwrap_err();

    assert!(matches!(&error, Error::NotFound { query } if query == "from handler"), "{error:?}");
    assert!(matches!(processor.write(b"<p></p>"), Err(Error::InvalidStreamingState { .. })));
    assert!(matches!(processor.end(), Err(Error::InvalidStreamingState { .. })));
}

#[test]
fn test_on_handlers_reject_invalid_selectors_without_panicking() {
    let mut streaming = StreamingSoup::new();

    for selector in ["", "div[", ":::"] {
        assert!(
            matches!(
                streaming.on_element(selector, |_| Ok(())),
                Err(Error::StreamingSelectorError { .. })
            ),
            "on_element({selector:?})"
        );
        assert!(
            matches!(
                streaming.on_text(selector, |_| Ok(())),
                Err(Error::StreamingSelectorError { .. })
            ),
            "on_text({selector:?})"
        );
        assert!(
            matches!(
                streaming.on_end_tag(selector, |_| Ok(())),
                Err(Error::StreamingSelectorError { .. })
            ),
            "on_end_tag({selector:?})"
        );
    }
}

#[test]
fn test_start_with_output_streams_rewritten_bytes() {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut streaming = StreamingSoup::new();
    streaming.on_element("a", |el| el.set_attribute("rel", "noopener")).unwrap();

    let mut processor =
        streaming.start_with_output(move |bytes| sink.lock().unwrap().extend_from_slice(bytes));
    processor.write(b"<a hr").unwrap();
    processor.write(b"ef=\"x\">L</a>").unwrap();
    processor.end().unwrap();

    assert_eq!(*output.lock().unwrap(), b"<a href=\"x\" rel=\"noopener\">L</a>");
}

#[test]
fn test_streaming_soup_processing_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<StreamingSoup<state::Processing>>();
}
