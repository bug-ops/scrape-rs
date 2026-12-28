//! The streaming rewriter, fed in chunks.
//!
//! The first byte sets the chunk size, the rest is the document.

#![no_main]

use libfuzzer_sys::fuzz_target;
use scrape_core::StreamingSoup;

fuzz_target!(|data: &[u8]| {
    let Some((&chunk_size, document)) = data.split_first() else {
        return;
    };

    let mut streaming = StreamingSoup::new();
    let registered = streaming
        .on_element("*", |element| {
            let _ = element.tag_name();
            let attributes: Vec<_> = element.attributes().collect();
            for (name, value) in attributes {
                let _ = element.get_attribute(&name);
                element.set_attribute(&name, &value)?;
            }
            Ok(())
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
