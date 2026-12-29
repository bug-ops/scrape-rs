//! Node.js bindings for scrape-rs.
//!
//! This module provides Node.js bindings for the scrape-core library using napi-rs.
//!
//! ## Quick Start
//!
//! ```javascript
//! import { Soup, parseBatch } from '@fast-scrape/node';
//!
//! // Parse single document
//! const soup = new Soup("<div class='item'>Hello</div>");
//! const div = soup.find("div.item");
//! console.log(div.text); // "Hello"
//!
//! // Parse multiple documents in parallel
//! const htmls = ['<div>A</div>', '<div>B</div>'];
//! const soups = parseBatch(htmls);
//! ```

#![deny(clippy::all)]

mod async_parse;
mod batch;
mod config;
mod encoding;
mod error;
mod selector;
mod soup;
mod streaming;
mod tag;
mod text;

pub use async_parse::parse_batch_async;
pub use batch::{parse_batch, parse_batch_bytes};
pub use config::SoupConfig;
pub use encoding::{DecodeOptions, EncodingReport};
use napi_derive::napi;
pub use selector::CompiledSelector;
pub use soup::Soup;
pub use streaming::{
    ContentOptions, StreamingComment, StreamingDoctype, StreamingDocumentEnd, StreamingElement,
    StreamingEndTag, StreamingOptions, StreamingPassThrough, StreamingSoup,
};
pub use tag::Tag;
pub use text::TextOptions;

/// Get the library version.
#[napi]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
