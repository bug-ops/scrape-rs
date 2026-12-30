//! Holdout: the remaining edits that need an end tag, and the inputs that stay accepted (#470).

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::sync::{Arc, Mutex};

use scrape_core::{ContentType, Result, StreamingElement, StreamingSoup};

type Edit = fn(&mut StreamingElement<'_, '_, '_>);

fn rewrite(input: &str, selector: &str, edit: Edit) -> Result<String> {
    let mut streaming = StreamingSoup::new();
    streaming.on_element(selector, move |el| {
        edit(el);
        Ok(())
    })?;
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut processor = streaming
        .start_with_output(move |bytes| sink.lock().expect("lock").extend_from_slice(bytes));
    processor.write(input.as_bytes())?;
    processor.end()?;
    let output = output.lock().expect("lock").clone();
    Ok(String::from_utf8(output).expect("utf-8"))
}

#[test]
fn test_append_and_after_without_end_tag_are_errors_and_other_inputs_are_not() {
    let append: Edit = |el| el.append("[E]", ContentType::Html);
    let after: Edit = |el| el.after("[A]", ContentType::Html);
    for edit in [append, after] {
        for (input, selector) in [("<p>x", "p"), ("<ul><li>a<li>b</ul>z", "li")] {
            let error = rewrite(input, selector, edit).expect_err(input);
            assert!(format!("{error:?}").starts_with("MissingEndTag"), "{input}: {error:?}");
        }
    }

    // Void and self-closing foreign elements have no content, so nothing is missing.
    let remove: Edit = |el| el.remove();
    assert_eq!(rewrite("<p><br>b</p>", "br", after).expect("void"), "<p><br>[A]b</p>");
    assert_eq!(rewrite("<svg><g/></svg>z", "g", remove).expect("foreign"), "<svg></svg>z");
    // Documented limit: only the name of the closing tag is compared.
    assert_eq!(rewrite("<p>x<div>keep</div></p>z", "p", remove).expect("limit"), "z");

    let before: Edit = |el| el.before("[B]", ContentType::Html);
    assert_eq!(rewrite("<p>x", "p", before).expect("before"), "[B]<p>x");
    assert!(rewrite("<p>x", "p", remove).is_err());
}
