//! Acceptance tests for #446 (stream encoding) and #445 (pass-through, document handlers).

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{
    assert_matches,
    sync::{Arc, Mutex},
};

use scrape_core::{
    ContentType, Error, StreamingConfig, StreamingSoup, streaming::MemoryLimitAction,
};

type Log = Arc<Mutex<Vec<String>>>;

fn push(log: &Log, entry: impl Into<String>) {
    log.lock().expect("lock").push(entry.into());
}

fn entries(log: &Log) -> Vec<String> {
    log.lock().expect("lock").clone()
}

/// Registers a handler that records the `title` of every `p`, then streams `chunks`.
fn titles(config: StreamingConfig, chunks: &[&[u8]]) -> scrape_core::Result<Vec<String>> {
    let log = Log::default();
    let sink = Arc::clone(&log);
    let mut streaming = StreamingSoup::with_config(config);
    streaming.on_element("p", move |el| {
        push(&sink, el.get_attribute("title").unwrap_or_default());
        Ok(())
    })?;
    let mut processor = streaming.start();
    for chunk in chunks {
        processor.write(chunk)?;
    }
    processor.end()?;
    Ok(entries(&log))
}

const CYRILLIC: &[u8] = b"<p title=\"\xcf\xf0\">x</p>";

#[test]
fn test_encoding_label_decodes_page_without_meta() {
    let config = StreamingConfig::new().encoding("windows-1251");
    assert_eq!(titles(config, &[CYRILLIC]).expect("stream"), ["\u{41f}\u{440}"]);
}

#[test]
fn test_encoding_label_beats_meta() {
    let config = StreamingConfig::new().encoding("windows-1251");
    let chunks: [&[u8]; 2] = [b"<meta charset=windows-1252>", CYRILLIC];
    assert_eq!(titles(config, &chunks).expect("stream"), ["\u{41f}\u{440}"]);
}

#[test]
fn test_byte_order_mark_beats_label_when_split_byte_by_byte() {
    let config = StreamingConfig::new().encoding("windows-1251");
    let tail = "<p title=\"\u{e9}\">x</p>";
    let chunks: [&[u8]; 4] = [b"\xef", b"\xbb", b"\xbf", tail.as_bytes()];
    assert_eq!(titles(config, &chunks).expect("stream"), ["\u{e9}"]);
}

#[test]
fn test_unknown_encoding_label_is_ignored() {
    let config = StreamingConfig::new().encoding("no-such-charset");
    let html = "<p title=\"\u{e9}\">x</p>";
    assert_eq!(titles(config, &[html.as_bytes()]).expect("stream"), ["\u{e9}"]);
}

#[test]
fn test_utf16_label_or_byte_order_mark_is_an_error_and_fails_the_stream() {
    for (label, input) in [(Some("utf-16le"), &b"<p>x</p>"[..]), (None, &b"\xff\xfe<\0p\0>\0"[..])]
    {
        let mut config = StreamingConfig::new();
        if let Some(label) = label {
            config = config.encoding(label);
        }
        let mut processor = StreamingSoup::with_config(config).start();
        assert_matches!(processor.write(input), Err(Error::Streaming(_)), "{label:?}");
        assert_matches!(processor.write(b"x"), Err(Error::InvalidStreamingState { .. }));
    }
}

#[test]
fn test_held_prefix_bytes_are_part_of_the_output() {
    for input in [&b"ab"[..], b"\xef\xbb\xbf<i>y</i>", b"<i>y</i>"] {
        let output = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&output);
        let mut processor = StreamingSoup::with_config(StreamingConfig::new().encoding("utf-8"))
            .start_with_output(move |bytes| sink.lock().expect("lock").extend_from_slice(bytes));
        input.chunks(1).try_for_each(|c| processor.write(c)).expect("write");
        processor.end().expect("end");
        assert_eq!(*output.lock().expect("lock"), input);
    }
}

/// An unfinished tag longer than the memory limit, with content around it.
fn oversized_page() -> Vec<u8> {
    format!("<p>before</p><a title=\"{}\">t</a><!--c--><p>after</p>", "x".repeat(4000)).into_bytes()
}

#[test]
fn test_pass_through_copies_input_at_every_chunk_size() {
    let input = oversized_page();
    for size in 1..=400 {
        let output = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&output);
        let ended = Log::default();
        let end_log = Arc::clone(&ended);
        let mut streaming = StreamingSoup::with_config(
            StreamingConfig::new().max_memory(1024).on_memory_limit(MemoryLimitAction::PassThrough),
        );
        streaming.on_element("a", |_| Ok(())).expect("selector");
        let _registered = streaming.on_document_end(move |_| {
            push(&end_log, "end");
            Ok(())
        });
        let mut processor = streaming
            .start_with_output(move |bytes| sink.lock().expect("lock").extend_from_slice(bytes));
        input.chunks(size).try_for_each(|c| processor.write(c)).expect("write");
        let finished = processor.end().expect("end");

        assert!(finished.stats().passed_through, "chunk size {size}");
        assert_eq!(entries(&ended).len(), 0, "chunk size {size}");
        assert!(*output.lock().expect("lock") == input, "chunk size {size}");
    }
}

#[test]
fn test_memory_limit_fails_by_default() {
    let mut streaming = StreamingSoup::with_config(StreamingConfig::new().max_memory(1024));
    streaming.on_element("a", |_| Ok(())).expect("selector");
    let mut processor = streaming.start();
    let result = oversized_page().chunks(100).try_for_each(|c| processor.write(c));
    assert_matches!(result, Err(Error::StreamingMemoryLimit { max_memory: 1024 }));
}

#[test]
fn test_input_within_the_limit_is_not_passed_through() {
    let config = StreamingConfig::new().on_memory_limit(MemoryLimitAction::PassThrough);
    let mut processor = StreamingSoup::with_config(config).start();
    processor.write(b"<p>x</p>").expect("write");
    assert!(!processor.end().expect("end").stats().passed_through);
}

fn rewrite(mut streaming_setup: impl FnMut(&mut StreamingSoup), html: &str) -> String {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut streaming = StreamingSoup::new();
    streaming_setup(&mut streaming);
    let mut processor = streaming
        .start_with_output(move |bytes| sink.lock().expect("lock").extend_from_slice(bytes));
    processor.write(html.as_bytes()).expect("write");
    processor.end().expect("end");
    let bytes = output.lock().expect("lock").clone();
    String::from_utf8(bytes).expect("utf-8")
}

#[test]
fn test_on_doctype_reports_name_and_identifiers() {
    let log = Log::default();
    let sink = Arc::clone(&log);
    let html = r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0//EN" "x.dtd"><p></p>"#;
    let out = rewrite(
        |streaming| {
            let sink = Arc::clone(&sink);
            let _registered = streaming.on_doctype(move |doctype| {
                push(
                    &sink,
                    format!(
                        "{:?} {:?} {:?}",
                        doctype.name(),
                        doctype.public_id(),
                        doctype.system_id()
                    ),
                );
                Ok(())
            });
        },
        html,
    );
    assert_eq!(out, html);
    assert_eq!(entries(&log), [r#"Some("html") Some("-//W3C//DTD XHTML 1.0//EN") Some("x.dtd")"#]);
}

#[test]
fn test_on_comment_sees_every_comment_and_last_edit_wins() {
    let log = Log::default();
    let sink = Arc::clone(&log);
    let out = rewrite(
        |streaming| {
            let sink = Arc::clone(&sink);
            let _registered = streaming.on_comment(move |comment| {
                let text = comment.text().to_string();
                push(&sink, text.clone());
                if text == "a" {
                    comment.remove();
                }
                if text == "b" {
                    comment.remove();
                    comment.replace("<i>", ContentType::Html);
                }
                if text == "c" {
                    comment.replace("<i>", ContentType::Html);
                    comment.remove();
                }
                Ok(())
            });
        },
        "<!--a--><p><!--b--></p><!--c--><!--d-->",
    );
    assert_eq!(entries(&log), ["a", "b", "c", "d"]);
    assert_eq!(out, "<p><i></p><!--d-->");
}

#[test]
fn test_on_document_end_appends_once() {
    let out = rewrite(
        |streaming| {
            let _registered = streaming.on_document_end(|end| {
                end.append("<hr>", ContentType::Html);
                end.append("<hr>", ContentType::Text);
                Ok(())
            });
        },
        "<p>x</p>",
    );
    assert_eq!(out, "<p>x</p><hr>&lt;hr&gt;");
}

#[test]
fn test_document_handler_error_ends_the_stream() {
    let mut streaming = StreamingSoup::new();
    let _registered = streaming.on_comment(|_| Err(Error::handler_error("boom")));
    let mut processor = streaming.start();
    assert_matches!(processor.write(b"<!--x-->"), Err(Error::HandlerError { .. }));
    assert_matches!(processor.write(b"y"), Err(Error::InvalidStreamingState { .. }));
}
