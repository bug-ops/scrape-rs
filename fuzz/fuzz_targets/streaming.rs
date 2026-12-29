//! The streaming rewriter, fed in chunks.
//!
//! The first byte sets the chunk size, the rest is the document.

#![no_main]

use libfuzzer_sys::fuzz_target;
use scrape_core::{StreamingSoup, streaming::ContentType};

fuzz_target!(|data: &[u8]| {
    let Some((&chunk_size, document)) = data.split_first() else {
        return;
    };

    let mut streaming = StreamingSoup::new();
    let registered = streaming
        .on_element("*", |element| {
            // The way the bindings edit: on an owned copy that is applied afterwards.
            let mut detached = element.detach();
            let tag = detached.tag_name();
            let attributes: Vec<_> = detached.attributes().collect();
            for (name, value) in attributes {
                let _ = detached.get_attribute(&name);
                detached.set_attribute(&name, &value)?;
                // A value is an arbitrary name, which is mostly refused.
                let _ = detached.set_attribute(&value, &name);
                if value.len() % 2 == 0 {
                    detached.remove_attribute(&name);
                }
            }
            detached.before(&tag, ContentType::Text);
            match tag.len() % 5 {
                0 => detached.set_inner_content(&tag, ContentType::Text),
                1 => detached.replace(&tag, ContentType::Html),
                2 => detached.remove_and_keep_content(),
                3 => detached.remove(),
                _ => {
                    detached.prepend(&tag, ContentType::Html);
                    detached.append(&tag, ContentType::Text);
                    detached.after(&tag, ContentType::Html);
                }
            }
            element.apply(detached)
        })
        .and_then(|streaming| streaming.on_text("*", |_| Ok(())))
        .and_then(|streaming| streaming.on_end_tag("div, p, li", |_| Ok(())));
    assert!(registered.is_ok(), "the fixed selectors are supported");

    let mut processor = streaming.start_with_output(|_| {});
    for chunk in document.chunks(usize::from(chunk_size) + 1) {
        if processor.write(chunk).is_err() {
            return;
        }
    }
    let _ = processor.end();
});
