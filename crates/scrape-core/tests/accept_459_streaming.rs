//! Acceptance tests for #459: the handler of the switch to pass-through.

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{
    assert_matches,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use scrape_core::{
    ContentType, Error, StreamingConfig, StreamingSoup, streaming::MemoryLimitAction,
};

type Output = Arc<Mutex<Vec<u8>>>;

fn passing(max_memory: usize) -> StreamingSoup {
    StreamingSoup::with_config(
        StreamingConfig::new()
            .max_memory(max_memory)
            .on_memory_limit(MemoryLimitAction::PassThrough),
    )
}

fn sink(output: &Output) -> impl FnMut(&[u8]) + Send + use<> {
    let output = Arc::clone(output);
    move |bytes: &[u8]| output.lock().expect("lock").extend_from_slice(bytes)
}

fn text(output: &Output) -> String {
    String::from_utf8(output.lock().expect("lock").clone()).expect("utf-8")
}

/// Cut at 3/4: a tag split across writes is held whole, and only held bytes count.
fn split(input: &str) -> (&[u8], &[u8]) {
    input.as_bytes().split_at(input.len() * 3 / 4)
}

/// A start tag that does not fit in 4096 bytes.
fn oversized() -> String {
    format!("<a title='{}'>x</a>", "y".repeat(8192))
}

#[test]
fn test_on_pass_through_appends_between_rewritten_and_unchanged_output() {
    let output = Output::default();
    let mut streaming = passing(4096);
    streaming.on_element("a", |el| el.set_attribute("rel", "n")).expect("selector");
    streaming
        .on_pass_through(|pass| {
            pass.append("<m>", ContentType::Html);
            pass.append("<t>", ContentType::Text);
            Ok(())
        })
        .on_pass_through(|pass| {
            pass.append("second", ContentType::Html);
            Ok(())
        });
    let mut processor = streaming.start_with_output(sink(&output));

    processor.write(b"<a>1</a>").expect("write");
    let tag = oversized();
    let (head, tail) = split(&tag);
    processor.write(head).expect("write");
    processor.write(tail).expect("write");
    processor.write(b"<a>2</a>").expect("write");
    processor.end().expect("end");

    let expected = format!("<a rel=\"n\">1</a><m>&lt;t&gt;second{}<a>2</a>", oversized());
    assert_eq!(text(&output), expected);
}

#[test]
fn test_on_pass_through_runs_once_and_only_at_the_switch() {
    for (input, expected) in [("<a>1</a>".to_string(), 0), (oversized(), 1)] {
        let runs = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&runs);
        let mut streaming = passing(4096);
        streaming.on_element("a", |_| Ok(())).expect("selector");
        streaming.on_pass_through(move |_| {
            seen.fetch_add(1, Ordering::Relaxed);
            Ok(())
        });
        let mut processor = streaming.start();

        for _ in 0..2 {
            let (head, tail) = split(&input);
            processor.write(head).expect("write");
            processor.write(tail).expect("write");
        }
        processor.end().expect("end");

        assert_eq!(runs.load(Ordering::Relaxed), expected);
    }
}

#[test]
fn test_on_pass_through_error_fails_the_write_and_the_stream() {
    let output = Output::default();
    let mut streaming = passing(4096);
    streaming.on_element("a", |_| Ok(())).expect("selector");
    streaming.on_pass_through(|_| Err(Error::handler_error("no marker")));
    let mut processor = streaming.start_with_output(sink(&output));

    let tag = oversized();
    let (head, tail) = split(&tag);
    let error =
        processor.write(head).and_then(|()| processor.write(tail)).expect_err("handler error");

    assert!(error.to_string().contains("no marker"), "{error}");
    assert_matches!(processor.write(b"x"), Err(Error::InvalidStreamingState { .. }));
    assert!(text(&output).starts_with("<a title='yyy"), "held input reaches the sink");
}

#[test]
fn test_on_pass_through_can_split_a_comment() {
    let html = format!("<!-- c {} --><b>z</b>", "y".repeat(3000));
    let output = Output::default();
    let mut streaming = passing(2000);
    streaming.on_element("b", |_| Ok(())).expect("selector");
    streaming.on_pass_through(|pass| {
        pass.append("@@", ContentType::Html);
        Ok(())
    });
    let mut processor = streaming.start_with_output(sink(&output));

    let (head, tail) = html.as_bytes().split_at(3);
    processor.write(head).expect("write");
    processor.write(tail).expect("write");
    processor.end().expect("end");

    assert!(text(&output).starts_with("<!@@-- c "), "{:.20}", text(&output));
}

#[test]
fn test_on_pass_through_never_runs_when_the_limit_fails_the_stream() {
    let runs = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&runs);
    let mut streaming = StreamingSoup::with_config(
        StreamingConfig::new().max_memory(4096).on_memory_limit(MemoryLimitAction::Fail),
    );
    streaming.on_element("a", |_| Ok(())).expect("selector");
    streaming.on_pass_through(move |_| {
        seen.fetch_add(1, Ordering::Relaxed);
        Ok(())
    });
    let mut processor = streaming.start();

    let tag = oversized();
    let (head, tail) = split(&tag);
    let result = processor.write(head).and_then(|()| processor.write(tail));

    assert!(matches!(result, Err(Error::StreamingMemoryLimit { .. })));
    assert_eq!(runs.load(Ordering::Relaxed), 0);
}
