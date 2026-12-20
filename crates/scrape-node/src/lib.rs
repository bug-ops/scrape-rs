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

mod batch;
mod config;
mod error;
mod selector;
mod soup;
mod tag;

pub use batch::parse_batch;
pub use config::SoupConfig;
use napi_derive::napi;
pub use selector::CompiledSelector;
pub use soup::Soup;
pub use tag::Tag;

/// Get the library version.
#[napi]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
