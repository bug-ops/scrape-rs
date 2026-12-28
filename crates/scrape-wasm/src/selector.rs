//! WASM wrapper for CompiledSelector.

use scrape_core::query::CompiledSelector as CoreCompiledSelector;
use wasm_bindgen::prelude::*;

use crate::error::{js_error, string_arg};

/// A pre-compiled CSS selector for efficient repeated matching.
///
/// Compiled selectors avoid the overhead of parsing the selector string on each query.
///
/// @example
/// ```javascript
/// import init, { CompiledSelector, Soup } from '@fast-scrape/wasm';
///
/// await init();
///
/// const selector = CompiledSelector.compile("div.item");
/// const soup = new Soup("<div class='item'>A</div><div class='item'>B</div>");
/// const items = soup.selectCompiled(selector);
/// console.log(items.length); // 2
/// ```
#[wasm_bindgen]
pub struct CompiledSelector {
    pub(crate) inner: CoreCompiledSelector,
}

#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
impl CompiledSelector {
    /// Compile a CSS selector string.
    ///
    /// @param selector - The CSS selector to compile
    /// @returns A compiled selector
    /// @throws Error if the selector syntax is invalid
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid or not a string.
    pub fn compile(
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
    ) -> Result<Self, JsValue> {
        let selector = string_arg(&selector, "selector")?;
        CoreCompiledSelector::compile(&selector).map(|inner| Self { inner }).map_err(js_error)
    }

    /// Get the original selector string.
    ///
    /// @returns The selector string that was compiled
    #[wasm_bindgen(getter)]
    pub fn source(&self) -> String {
        self.inner.source().to_string()
    }
}
