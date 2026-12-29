//! The streaming rewriter, fed in chunks.
//!
//! The first byte sets the chunk size, the second chooses the [`Setup`], the rest is the document.

#![no_main]

use std::sync::{
    Arc, Mutex, PoisonError,
    atomic::{AtomicUsize, Ordering},
};

use libfuzzer_sys::fuzz_target;
use scrape_core::{
    Result, StreamingConfig, StreamingElement, StreamingSoup,
    streaming::{ContentType, MemoryLimitAction},
};

/// Selectors that compare a value, so that start tags are verified against decoded values.
const BY_VALUE: [&str; 4] =
    [r#"p[title="x\FFFD y"]"#, r#"[title="A & B" i]"#, ".a", r#"a:not([href^="/"])"#];

/// The configuration and the handlers of one run, a group of bits each.
#[derive(Clone, Copy)]
struct Setup(u8);

impl Setup {
    fn config(self) -> StreamingConfig {
        let mut config = StreamingConfig::new();
        config = match self.0 & 0b11 {
            1 => config.max_memory(1024),
            2 => config.max_memory(4096),
            3 => config.max_memory(16384),
            _ => config,
        };
        if self.passes_through() {
            config = config.on_memory_limit(MemoryLimitAction::PassThrough);
        }
        match (self.0 >> 3) & 0b11 {
            1 => config.encoding("windows-1251"),
            2 => config.encoding("utf-16le"),
            3 => config.encoding("unknown"),
            _ => config,
        }
    }

    const fn passes_through(self) -> bool {
        self.0 & 0x04 != 0
    }

    const fn selects_by_value(self) -> bool {
        self.0 & 0x20 != 0
    }

    /// Whether the handlers that are not about an element or its text are registered.
    const fn watches_document(self) -> bool {
        self.0 & 0x40 != 0
    }

    /// Whether the handlers edit, and the text is read, which can rewrite it.
    const fn edits(self) -> bool {
        self.0 & 0x80 != 0
    }
}

/// Edits the element the way the bindings do: on an owned copy that is applied afterwards.
fn edit(element: &mut StreamingElement<'_, '_, '_>) -> Result<()> {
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
}

fn register(streaming: &mut StreamingSoup, setup: Setup, passes: &Arc<AtomicUsize>) -> Result<()> {
    let edits = setup.edits();
    let by_value = setup.selects_by_value();
    let selectors: &[&str] = if by_value { &BY_VALUE } else { &["*"] };
    for selector in selectors {
        streaming.on_element(selector, move |element| {
            if edits { edit(element) } else { element.apply(element.detach()) }
        })?;
        if edits {
            streaming.on_text(selector, |_| Ok(()))?;
        }
    }
    if !setup.watches_document() {
        return Ok(());
    }

    let closed: &[&str] = if by_value { &BY_VALUE } else { &["div, p, li"] };
    for selector in closed {
        streaming.on_end_tag(selector, move |end| {
            if edits {
                let name = end.tag_name().to_owned();
                end.before(&name, ContentType::Text);
                end.after(&name, ContentType::Html);
            }
            Ok(())
        })?;
    }
    let passes = Arc::clone(passes);
    streaming
        .on_doctype(|_| Ok(()))
        .on_comment(move |comment| {
            if edits {
                match comment.text().len() % 3 {
                    0 => comment.remove(),
                    1 => comment.replace("<c>", ContentType::Text),
                    _ => {}
                }
            }
            Ok(())
        })
        .on_document_end(move |end| {
            if edits {
                end.append("<!-- end -->", ContentType::Html);
            }
            Ok(())
        })
        .on_pass_through(move |switch| {
            passes.fetch_add(1, Ordering::Relaxed);
            if edits {
                switch.append("<!-- pass -->", ContentType::Html);
            }
            Ok(())
        });
    Ok(())
}

fuzz_target!(|data: &[u8]| {
    let [chunk_size, setup, document @ ..] = data else {
        return;
    };
    let setup = Setup(*setup);

    let passes = Arc::new(AtomicUsize::new(0));
    let mut streaming = StreamingSoup::with_config(setup.config());
    let registered = register(&mut streaming, setup, &passes);
    assert!(registered.is_ok(), "the fixed selectors are supported");

    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut processor = streaming.start_with_output(move |bytes| {
        sink.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(bytes);
    });
    for chunk in document.chunks(usize::from(*chunk_size) + 1) {
        if processor.write(chunk).is_err() {
            return;
        }
    }
    let Ok(finished) = processor.end() else {
        return;
    };

    let passed_through = finished.stats().passed_through;
    assert!(!passed_through || setup.passes_through());
    if setup.watches_document() {
        assert_eq!(passes.load(Ordering::Relaxed), usize::from(passed_through));
    }
    if !setup.edits() {
        assert_eq!(*output.lock().unwrap_or_else(PoisonError::into_inner), document);
    }
});
