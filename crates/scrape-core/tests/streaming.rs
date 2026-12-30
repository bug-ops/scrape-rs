//! Integration tests for streaming HTML parsing.

#![cfg(feature = "streaming")]

use std::{
    assert_matches,
    sync::{Arc, Mutex},
};

use scrape_core::{
    ContentType, Error, Result, StreamingConfig, StreamingElement, StreamingSoup,
    streaming::MemoryLimitAction,
};

#[expect(clippy::unwrap_used, reason = "a poisoned lock or non-UTF-8 output fails the test")]
fn rewrite(streaming: StreamingSoup, input: &str) -> Result<String> {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut processor =
        streaming.start_with_output(move |bytes| sink.lock().unwrap().extend_from_slice(bytes));
    processor.write(input.as_bytes())?;
    processor.end()?;

    let output = output.lock().unwrap().clone();
    Ok(String::from_utf8(output).unwrap())
}

#[test]
fn test_streaming_element_handler() -> Result<()> {
    let mut streaming = StreamingSoup::new();

    // Track elements found
    let found_elements = Arc::new(Mutex::new(Vec::new()));
    let found_clone = Arc::clone(&found_elements);

    streaming.on_element("div", move |el| {
        found_clone.lock().unwrap().push(el.tag_name());
        Ok(())
    })?;

    let mut processor = streaming.start();
    processor.write(b"<html><body><div>one</div><div>two</div></body></html>")?;
    let finished = processor.end()?;

    // Verify elements were found
    assert_eq!(found_elements.lock().unwrap().len(), 2);
    assert_eq!(found_elements.lock().unwrap()[0], "div");
    assert_eq!(found_elements.lock().unwrap()[1], "div");

    // Verify stats
    assert_eq!(finished.stats().elements_count, 2);
    assert!(finished.stats().bytes_processed > 0);

    Ok(())
}

#[test]
fn test_streaming_content_insertion_methods() -> Result<()> {
    type Insert = fn(&mut StreamingElement<'_, '_, '_>, &str, ContentType);
    type Expected = fn(&str) -> String;
    let cases: [(Insert, Expected); 6] = [
        (|el, c, t| el.before(c, t), |c| format!("{c}<p>x</p>")),
        (|el, c, t| el.after(c, t), |c| format!("<p>x</p>{c}")),
        (|el, c, t| el.prepend(c, t), |c| format!("<p>{c}x</p>")),
        (|el, c, t| el.append(c, t), |c| format!("<p>x{c}</p>")),
        (|el, c, t| el.set_inner_content(c, t), |c| format!("<p>{c}</p>")),
        (|el, c, t| el.replace(c, t), str::to_owned),
    ];

    for (insert, expected) in cases {
        for (content_type, inserted) in
            [(ContentType::Text, "&lt;i&gt;"), (ContentType::Html, "<i>")]
        {
            let mut streaming = StreamingSoup::new();
            streaming.on_element("p", move |el| {
                insert(el, "<i>", content_type);
                Ok(())
            })?;

            let output = rewrite(streaming, "<p>x</p>")?;
            assert_eq!(output, expected(inserted), "{content_type:?}");
        }
    }
    Ok(())
}

type Edit = fn(&mut StreamingElement<'_, '_, '_>);

/// The edits that need the end tag of the element (#470).
const NEED_END_TAG: [Edit; 6] = [
    |el| el.append("[E]", ContentType::Html),
    |el| el.after("[A]", ContentType::Html),
    |el| el.set_inner_content("[I]", ContentType::Html),
    |el| el.replace("[R]", ContentType::Html),
    |el| el.remove(),
    |el| el.remove_and_keep_content(),
];

fn editing(edits: &[(&str, Edit)]) -> Result<StreamingSoup> {
    let mut streaming = StreamingSoup::new();
    for &(selector, edit) in edits {
        streaming.on_element(selector, move |el| {
            edit(el);
            Ok(())
        })?;
    }
    Ok(streaming)
}

#[test]
fn test_streaming_edits_that_need_no_end_tag_work_without_one() -> Result<()> {
    let before: Edit = |el| el.before("[B]", ContentType::Html);
    let prepend: Edit = |el| el.prepend("[P]", ContentType::Html);
    let cases = [
        ("<p>x", "p", before, "[B]<p>x"),
        ("<p>x", "p", prepend, "<p>[P]x"),
        ("<ul><li>a<li>b</ul>z", "li", before, "<ul>[B]<li>a[B]<li>b</ul>z"),
        ("<ul><li>a<li>b</ul>z", "li", prepend, "<ul><li>[P]a<li>[P]b</ul>z"),
    ];

    for (input, selector, edit, expected) in cases {
        assert_eq!(rewrite(editing(&[(selector, edit)])?, input)?, expected, "{input}");
    }
    Ok(())
}

#[test]
fn test_streaming_edits_that_need_an_end_tag_fail_without_one() -> Result<()> {
    for edit in NEED_END_TAG {
        let mut processor = editing(&[("li", edit)])?.start();
        assert_matches!(
            processor.write(b"<ul><li>a<li>b</ul>z"),
            Err(Error::MissingEndTag { tag_name }) if tag_name == "li"
        );
        assert_matches!(processor.write(b"x"), Err(Error::InvalidStreamingState { .. }));

        let mut processor = editing(&[("p", edit)])?.start();
        processor.write(b"<p>x</p")?;
        assert_matches!(
            processor.end().map(drop),
            Err(Error::MissingEndTag { tag_name }) if tag_name == "p"
        );
    }
    Ok(())
}

#[test]
fn test_streaming_edits_of_void_and_self_closing_foreign_elements_work() -> Result<()> {
    for edit in NEED_END_TAG {
        for (input, selector) in [("<div><br>x</div>", "br"), ("<svg><g/>x</svg>", "g")] {
            assert!(rewrite(editing(&[(selector, edit)])?, input).is_ok(), "{input}");
        }
    }
    Ok(())
}

#[test]
fn test_streaming_edits_of_one_element_by_two_handlers_wait_for_one_end_tag() -> Result<()> {
    let append: Edit = |el| el.append("[E]", ContentType::Html);
    let after: Edit = |el| {
        el.after("[A]", ContentType::Html);
        el.after("[B]", ContentType::Html);
    };
    let edits = [("li", append), (".x", after)];

    let output = rewrite(editing(&edits)?, "<ul><li class=x>a</li></ul>")?;

    assert_eq!(output, "<ul><li class=x>a[E]</li>[B][A]</ul>");
    assert_matches!(
        rewrite(editing(&edits)?, "<ul><li class=x>a</ul>"),
        Err(Error::MissingEndTag { .. })
    );
    Ok(())
}

/// Pins the documented limit: only the names of the tags are compared.
#[test]
fn test_streaming_does_not_detect_an_element_closed_before_its_end_tag() -> Result<()> {
    let remove: Edit = |el| el.remove();

    let output = rewrite(editing(&[("p", remove)])?, "<p>x<div>keep</div></p>z")?;

    assert_eq!(output, "z");
    Ok(())
}

#[test]
fn test_streaming_pass_through_does_not_check_end_tags() -> Result<()> {
    let config = StreamingConfig::new()
        .max_memory(16 * 1024)
        .on_memory_limit(MemoryLimitAction::PassThrough);
    let mut streaming = StreamingSoup::with_config(config);
    // The handler on `a` makes the unfinished tag below count against the limit.
    streaming.on_element("p, a", |el| {
        el.remove();
        Ok(())
    })?;
    let mut processor = streaming.start();

    processor.write(b"<p>x")?;
    processor.write(format!("<a title='{}", "x".repeat(32 * 1024)).as_bytes())?;
    assert!(processor.passed_through());

    assert!(processor.end()?.stats().passed_through);
    Ok(())
}

#[test]
fn test_streaming_element_modification() -> Result<()> {
    let mut streaming = StreamingSoup::new();

    // Modify all links
    streaming.on_element("a", |el| {
        el.set_attribute("target", "_blank")?;
        el.set_attribute("rel", "noopener")?;
        Ok(())
    })?;

    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut processor =
        streaming.start_with_output(move |bytes| sink.lock().unwrap().extend_from_slice(bytes));
    processor.write(b"<a href='test.html'>Link</a>")?;
    processor.end()?;

    // Verify output contains modifications
    let output = String::from_utf8(output.lock().unwrap().clone()).unwrap();
    assert!(output.contains("target=\"_blank\""));
    assert!(output.contains("rel=\"noopener\""));

    Ok(())
}

#[test]
fn test_streaming_multi_chunk() -> Result<()> {
    let mut streaming = StreamingSoup::new();

    let count = Arc::new(Mutex::new(0));
    let count_clone = Arc::clone(&count);

    streaming.on_element("p", move |_el| {
        *count_clone.lock().unwrap() += 1;
        Ok(())
    })?;

    let mut processor = streaming.start();

    // Write in multiple chunks
    processor.write(b"<html><body>")?;
    processor.write(b"<p>First</p>")?;
    processor.write(b"<p>Second</p>")?;
    processor.write(b"</body></html>")?;

    let finished = processor.end()?;

    let count_value = *count.lock().unwrap();
    assert_eq!(count_value, 2);
    assert_eq!(finished.stats().elements_count, count_value);

    Ok(())
}

#[test]
fn test_streaming_selector_specificity() -> Result<()> {
    let mut streaming = StreamingSoup::new();

    let classes = Arc::new(Mutex::new(Vec::new()));
    let classes_clone = Arc::clone(&classes);

    streaming.on_element("div.special", move |el| {
        if let Some(class) = el.get_attribute("class") {
            classes_clone.lock().unwrap().push(class);
        }
        Ok(())
    })?;

    let mut processor = streaming.start();
    processor.write(b"<div class='normal'>Normal</div><div class='special'>Special</div>")?;
    let finished = processor.end()?;

    // Should only match .special
    assert_eq!(classes.lock().unwrap().len(), 1);
    assert_eq!(classes.lock().unwrap()[0], "special");
    assert_eq!(finished.stats().elements_count, 1);

    Ok(())
}

#[test]
fn test_streaming_handler_error_propagation() -> Result<()> {
    let mut streaming = StreamingSoup::new();

    streaming
        .on_element("div", |_el| Err(scrape_core::Error::handler_error("intentional failure")))?;

    let mut processor = streaming.start();
    let result = processor.write(b"<div>content</div>");

    // Should propagate handler error
    assert!(result.is_err());

    Ok(())
}

#[test]
fn test_streaming_attribute_operations() -> Result<()> {
    let mut streaming = StreamingSoup::new();

    let attrs = Arc::new(Mutex::new(Vec::new()));
    let attrs_clone = Arc::clone(&attrs);

    streaming.on_element("img", move |el| {
        // Read attribute
        if let Some(src) = el.get_attribute("src") {
            attrs_clone.lock().unwrap().push(src);
        }

        // Modify attributes
        el.set_attribute("loading", "lazy")?;
        el.remove_attribute("alt");

        Ok(())
    })?;

    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut processor =
        streaming.start_with_output(move |bytes| sink.lock().unwrap().extend_from_slice(bytes));
    processor.write(b"<img src='test.jpg' alt='Test'>")?;
    processor.end()?;

    // Verify attribute was read
    assert_eq!(attrs.lock().unwrap().len(), 1);
    assert_eq!(attrs.lock().unwrap()[0], "test.jpg");

    // Verify output has modifications
    let output = String::from_utf8(output.lock().unwrap().clone()).unwrap();
    assert!(output.contains("loading=\"lazy\""));
    assert!(!output.contains("alt="));

    Ok(())
}

#[test]
fn test_streaming_empty_selector() {
    let mut streaming = StreamingSoup::new();
    let result = streaming.on_element("", |_el| Ok(()));
    assert!(result.is_err());
}

#[test]
fn test_streaming_no_handlers() -> Result<()> {
    let streaming = StreamingSoup::new();
    let mut processor = streaming.start();

    processor.write(b"<div>content</div>")?;
    let finished = processor.end()?;

    // Should pass through without processing
    assert_eq!(finished.stats().elements_count, 0);
    assert_eq!(finished.stats().bytes_processed, 18); // "<div>content</div>"

    Ok(())
}

#[test]
fn test_streaming_stats_accumulation() -> Result<()> {
    let mut streaming = StreamingSoup::new();

    streaming.on_element("div", |_el| Ok(()))?;

    let mut processor = streaming.start();

    processor.write(b"<div>1</div>")?;
    processor.write(b"<div>2</div>")?;
    processor.write(b"<div>3</div>")?;

    let finished = processor.end()?;

    // Stats should accumulate across chunks
    assert_eq!(finished.stats().elements_count, 3);
    assert_eq!(finished.stats().bytes_processed, 36); // 3 * 12 bytes

    Ok(())
}

#[test]
fn test_document_handlers_are_not_counted_as_elements() -> Result<()> {
    let mut streaming = StreamingSoup::new();
    streaming
        .on_element("p", |_el| Ok(()))?
        .on_doctype(|_doctype| Ok(()))
        .on_comment(|_comment| Ok(()))
        .on_document_end(|_end| Ok(()));

    let mut processor = streaming.start();
    processor.write(b"<!DOCTYPE html><!-- c --><p>x</p>")?;

    assert_eq!(processor.end()?.stats().elements_count, 1);
    Ok(())
}

#[test]
fn test_document_end_handler_error_is_returned_by_end() -> Result<()> {
    let mut streaming = StreamingSoup::new();
    streaming.on_document_end(|_end| Err(Error::handler_error("no trailer")));

    let mut processor = streaming.start();
    processor.write(b"<p>x</p>")?;

    assert_matches!(
        processor.end().map(drop),
        Err(Error::HandlerError { message }) if message == "no trailer"
    );
    Ok(())
}

#[test]
fn test_labels_that_are_not_ascii_compatible_are_rejected() {
    for label in ["iso-2022-jp", "iso-2022-kr", "hz-gb-2312", "replacement"] {
        let config = StreamingConfig::new().encoding(label);
        let mut processor = StreamingSoup::with_config(config).start();

        assert_matches!(processor.write(b"<p>x</p>"), Err(Error::Streaming(_)), "{label}");
    }
}
