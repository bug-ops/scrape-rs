//! Error conversion utilities for WASM bindings.
//!
//! Every fallible export throws a value built here, so that the JavaScript error class of a
//! failure is chosen in one place.

use wasm_bindgen::prelude::*;

/// Builds the `Error` thrown for a failure reported by `scrape_core`, with its `Display` text.
pub fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsError::new(&error.to_string()).into()
}

/// Builds the `TypeError` thrown for an argument of the wrong type.
pub fn type_error(message: &str) -> JsValue {
    js_sys::TypeError::new(message).into()
}

/// Builds the `RangeError` thrown for a number outside its accepted values.
pub fn range_error(message: &str) -> JsValue {
    js_sys::RangeError::new(message).into()
}

/// Reads a string argument of an export.
///
/// Exports take strings as `JsValue`, because the generated glue traps on other values.
///
/// # Errors
///
/// Returns a `TypeError` naming the parameter if the value is not a string.
pub fn string_arg(value: &JsValue, name: &str) -> Result<String, JsValue> {
    value.as_string().ok_or_else(|| type_error(&format!("{name}: string expected")))
}
