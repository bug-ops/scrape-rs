//! Acceptance tests for #455: verifications of one start tag share its decoded element.

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]
#![expect(unsafe_code, reason = "a counting global allocator is the only view of the sharing")]

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

use scrape_core::StreamingSoup;

thread_local! {
    static ALLOCATED: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every call is forwarded to `System` unchanged; counting does not allocate.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATED.try_with(|bytes| bytes.set(bytes.get() + layout.size()));
        // SAFETY: the caller upholds the contract of `alloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System` with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

const ELEMENTS: usize = 500;

/// Bytes allocated while the elements are streamed past `registrations` non-matching handlers.
fn allocated(registrations: usize) -> usize {
    let mut streaming = StreamingSoup::new();
    for index in 0..registrations {
        streaming.on_element(&format!("a.c{index}"), |_| Ok(())).expect("selector");
    }
    let html = r#"<a class="x&amp;">"#.repeat(ELEMENTS);
    let mut processor = streaming.start();
    // The rewriter is built by the first write.
    processor.write(b"<p>").expect("write");

    let before = ALLOCATED.get();
    processor.write(html.as_bytes()).expect("write");
    ALLOCATED.get() - before
}

#[test]
fn test_more_registrations_do_not_decode_the_element_again() {
    let one = allocated(1);
    let many = allocated(41);

    let per_element_and_registration = many.saturating_sub(one) / (ELEMENTS * 40);

    assert!(
        per_element_and_registration < 64,
        "{per_element_and_registration} bytes per element and registration ({one} -> {many})"
    );
}
