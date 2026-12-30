//! Edits that need the end tag of an element fail when the element has none (#470).

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::sync::{Arc, Mutex};

use scrape_core::{ContentType, Result, StreamingElement, StreamingSoup};

type Edit = fn(&mut StreamingElement<'_, '_, '_>);

fn rewrite(input: &str, edits: &[(&str, Edit)]) -> Result<String> {
    let mut streaming = StreamingSoup::new();
    for &(selector, edit) in edits {
        streaming.on_element(selector, move |el| {
            edit(el);
            Ok(())
        })?;
    }
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut processor = streaming
        .start_with_output(move |bytes| sink.lock().expect("lock").extend_from_slice(bytes));
    processor.write(input.as_bytes())?;
    processor.end()?;
    let output = output.lock().expect("lock").clone();
    Ok(String::from_utf8(output).expect("utf-8"))
}

fn assert_missing_end_tag(input: &str, edits: &[(&str, Edit)], tag: &str) {
    let error = rewrite(input, edits).expect_err(input);
    let shown = format!("{error:?}");

    assert!(shown.starts_with("MissingEndTag"), "{input}: {shown}");
    assert!(shown.contains(&format!("tag_name: \"{tag}\"")), "{input}: {shown}");
    assert!(error.to_string().contains(tag), "{input}: {error}");
}

const REMOVE: Edit = |el| el.remove();
const REPLACE: Edit = |el| el.replace("[R]", ContentType::Html);
const UNWRAP: Edit = |el| el.remove_and_keep_content();
const INNER: Edit = |el| el.set_inner_content("[I]", ContentType::Html);

#[test]
fn test_edit_of_element_closed_by_another_end_tag_is_an_error() {
    for edit in [REMOVE, REPLACE, UNWRAP, INNER] {
        assert_missing_end_tag("<ul><li>a<li>b</ul>z", &[("li", edit)], "li");
    }
    assert_missing_end_tag("<ul><li>a<li>b</ul>z", &[("ul", INNER), ("li", REMOVE)], "li");
}

#[test]
fn test_edit_of_element_open_at_end_of_input_is_an_error() {
    for edit in [REMOVE, REPLACE, UNWRAP, INNER] {
        assert_missing_end_tag("<p>x", &[("p", edit)], "p");
    }
}
