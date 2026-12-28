//! WebAssembly bindings for scrape-rs.
//!
//! This module provides WASM bindings for the scrape-core library using wasm-bindgen.
//! It exposes a high-level API for parsing and querying HTML documents in browsers,
//! Deno, and edge environments (Cloudflare Workers, Vercel Edge).
//!
//! # Example
//!
//! ```javascript
//! import init, { Soup, parseBatch, version } from '@fast-scrape/wasm';
//!
//! await init();
//!
//! // Parse single document
//! const soup = new Soup("<div class='item'>Hello</div>");
//! const div = soup.find("div.item");
//! console.log(div.text); // "Hello"
//!
//! // Batch processing (sequential in WASM)
//! const soups = parseBatch(["<div>A</div>", "<div>B</div>"]);
//!
//! console.log("Version:", version());
//! ```

use wasm_bindgen::prelude::*;

mod config;
mod error;
mod options;
mod selector;
mod soup;
mod streaming;
mod tag;

pub use config::SoupConfig;
pub use selector::CompiledSelector;
pub use soup::Soup;
pub use streaming::{StreamingElement, StreamingSoup};
pub use tag::Tag;

use crate::{
    config::SoupConfigLike,
    error::{js_error, string_arg, type_error},
};

/// Initialize the WASM module.
///
/// Sets up the panic hook for better error messages in the browser console, and lets stream
/// objects hold their handlers.
/// This is called automatically when the module is loaded.
#[wasm_bindgen(start)]
pub fn init() {
    #[cfg(feature = "console_error_panic_hook")]
    console_error_panic_hook::set_once();
    streaming::install_handler_holding();
}

/// Parse multiple HTML documents.
///
/// Note: WASM does not support threads, so this processes documents sequentially.
/// For parallel processing in browsers, use Web Workers with separate WASM instances.
///
/// @param documents - Array of HTML strings to parse
/// @param config - Optional parsing configuration
/// @returns Array of Soup documents
///
/// @example
/// ```javascript
/// const soups = parseBatch(['<div>A</div>', '<div>B</div>']);
/// console.log(soups.length); // 2
/// ```
///
/// # Errors
///
/// Returns a `TypeError` unless `documents` is an array of strings, the error of a rejected
/// config, and otherwise an error naming the first document that fails to parse.
#[wasm_bindgen(js_name = "parseBatch")]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
pub fn parse_batch(
    #[wasm_bindgen(unchecked_param_type = "string[]")] documents: JsValue,
    config: Option<SoupConfigLike>,
) -> Result<Vec<Soup>, JsValue> {
    // An array-like value such as a string would otherwise be read element by element.
    if !js_sys::Array::is_array(&documents) {
        return Err(type_error("documents: array of strings expected"));
    }
    let documents = js_sys::Array::from(&documents)
        .iter()
        .enumerate()
        .map(|(index, html)| string_arg(&html, &format!("documents[{index}]")))
        .collect::<Result<Vec<_>, _>>()?;
    let core_config = SoupConfig::core_from_arg(config)?;

    documents
        .into_iter()
        .enumerate()
        .map(|(index, html)| {
            let soup = scrape_core::Soup::parse_with_config(&html, core_config.clone())
                .map_err(|e| js_error(format_args!("document {index}: {e}")))?;
            Ok(Soup::from_core(soup))
        })
        .collect()
}

/// Get the library version.
///
/// @returns Version string (e.g., "0.1.0")
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
