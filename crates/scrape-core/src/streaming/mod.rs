//! Streaming HTML parsing and rewriting.
//!
//! Unlike the DOM-based parser, which builds the entire document tree in memory, the
//! streaming parser processes HTML in chunks and reports it through callbacks.
//! No document tree is built, but memory is not constant: it grows with the number of
//! unclosed elements (the open-element stack) and with the length of an unterminated
//! token, such as a tag split across chunks, which is buffered whole. Both count against
//! [`StreamingConfig::max_memory`].
//!
//! # Features
//!
//! - **No DOM**: Process large documents without loading them into RAM
//! - **Callback-based**: Register handlers for elements, text, and end tags
//! - **HTML rewriting**: Modify HTML content on-the-fly during streaming
//! - **Document handlers**: See the doctype, every comment and the end of the document
//! - **End tags**: Insert content before or after the end tag of a matched element
//! - **Byte input**: A byte order mark, a label or a `meta` declaration chooses the encoding
//! - **Memory limit**: Fail at the limit, or copy the rest of the input to the output unchanged,
//!   with a handler at the switch
//! - **Typestate safety**: Compile-time enforcement of valid state transitions
//!
//! # Example
//!
//! ```
//! use scrape_core::{StreamingConfig, StreamingSoup};
//!
//! let mut streaming = StreamingSoup::with_config(StreamingConfig::new().buffer_size(8192));
//! streaming.on_element("a[href]", |el| {
//!     if let Some(href) = el.get_attribute("href") {
//!         println!("Found link: {href}");
//!     }
//!     Ok(())
//! })?;
//!
//! let mut processor = streaming.start();
//! processor.write(b"<html><body><a href='example.com'>Link</a></body></html>")?;
//! let finished = processor.end()?;
//! assert_eq!(finished.stats().elements_count, 1);
//! # Ok::<(), scrape_core::Error>(())
//! ```

mod attribute_value;
pub mod config;
mod detached;
mod document;
pub mod element;
mod failure;
pub(crate) mod handlers;
pub mod parser;
mod selector;
mod slot;

pub use config::{MemoryLimitAction, StreamingConfig};
pub use detached::DetachedElement;
pub use document::{
    StreamingComment, StreamingDoctype, StreamingDocumentEnd, StreamingPassThrough,
};
pub use element::{ContentType, StreamingElement, StreamingEndTag};
pub use failure::StreamingFailure;
pub use parser::{StreamingSoup, StreamingStats, state};
pub use slot::{SlotRefusal, StreamSlot};
