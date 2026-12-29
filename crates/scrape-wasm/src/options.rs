//! Optional option objects of exports, read property by property.

use js_sys::{Reflect, Uint8Array};
use wasm_bindgen::{JsCast, prelude::*};

use crate::{
    config::{flag_from_js, u32_from_js},
    error::{string_arg, type_error},
};

#[wasm_bindgen(typescript_custom_section)]
const OPTION_TYPES: &str = r#"
/** How `getText` joins the pieces of text. */
export interface TextOptions {
    /** Text put between two pieces. Default: "" */
    separator?: string;
    /** Trim each piece and skip the empty ones. Default: false */
    strip?: boolean;
}

/** Hints for `Soup.fromBytes`. A label that names no encoding is ignored. */
export interface DecodeOptions {
    /**
     * Label from the transport, such as the charset of a `Content-Type` header. It wins over a
     * `meta` declaration and loses to a byte order mark.
     */
    encoding?: string;
    /**
     * Encoding used when nothing declares one. Default: UTF-8 if the input is valid UTF-8,
     * windows-1252 otherwise
     */
    fallback?: string;
}

/** How a document given as bytes was decoded. */
export interface EncodingReport {
    /** Name of the encoding in the WHATWG Encoding Standard, such as `windows-1251`. */
    name: string;
    /** The rule that chose the encoding. */
    source: "bom" | "caller" | "meta" | "fallback";
    /** Whether malformed input was replaced with U+FFFD. */
    hadReplacements: boolean;
}

/** Options of a `StreamingSoup`. */
export interface StreamingOptions {
    /**
     * Limit of the memory the parser holds, in bytes, 0 to 4294967295. A limit below about
     * 4 KiB can be too small even for a short document. Default: 67108864
     */
    maxMemory?: number;
    /**
     * Label of the encoding of the input, such as the charset of a `Content-Type` header. A byte
     * order mark wins over it, and it wins over a `meta` declaration. A label that names no
     * encoding is ignored
     */
    encoding?: string;
    /**
     * At the memory limit, copy the rest of the input to the output unchanged instead of
     * failing. No handler runs on the rest except `onPassThrough`, so do not use it with
     * handlers that remove unsafe content. Default: false
     */
    passThroughOnMemoryLimit?: boolean;
}

/** How new content is read. */
export interface ContentOptions {
    /** Insert the content as HTML instead of escaping it. Default: false */
    html?: boolean;
}
"#;

/// An options argument; a missing argument and a missing property both mean the default.
pub struct Options(Option<JsValue>);

impl Options {
    /// Reads the argument `name`.
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` if the argument is neither missing nor an object.
    pub fn from_arg(arg: JsValue, name: &str) -> Result<Self, JsValue> {
        if arg.is_undefined() || arg.is_null() {
            return Ok(Self(None));
        }
        if !arg.is_object() {
            return Err(type_error(&format!("{name}: object expected")));
        }
        Ok(Self(Some(arg)))
    }

    fn get(&self, key: &str) -> Result<Option<JsValue>, JsValue> {
        let Some(object) = &self.0 else {
            return Ok(None);
        };
        let value = Reflect::get(object, &JsValue::from_str(key))?;
        Ok((!value.is_undefined()).then_some(value))
    }

    /// Reads a string property.
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` for another type, and the thrown value if the property cannot be
    /// read, as the other readers do.
    pub fn string(&self, key: &str) -> Result<Option<String>, JsValue> {
        self.get(key)?.map(|value| string_arg(&value, key)).transpose()
    }

    /// Reads a boolean property.
    ///
    /// # Errors
    ///
    /// As [`string`](Self::string).
    pub fn flag(&self, key: &str) -> Result<Option<bool>, JsValue> {
        self.get(key)?.map(|value| flag_from_js(&value, key)).transpose()
    }

    /// Reads an integer property in the `u32` range.
    ///
    /// # Errors
    ///
    /// As [`string`](Self::string), and a `RangeError` for a number out of range.
    pub fn integer(&self, key: &str) -> Result<Option<u32>, JsValue> {
        self.get(key)?.map(|value| u32_from_js(&value, key)).transpose()
    }
}

/// The decoding hints of a byte input export, read from an optional `DecodeOptions` argument.
pub struct DecodeHints {
    label: Option<String>,
    fallback: Option<String>,
}

impl DecodeHints {
    /// Reads the argument `options`.
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` if the argument or a property has the wrong type.
    pub fn from_arg(arg: JsValue) -> Result<Self, JsValue> {
        let options = Options::from_arg(arg, "options")?;
        Ok(Self { label: options.string("encoding")?, fallback: options.string("fallback")? })
    }

    /// The core form of the hints.
    pub fn to_core(&self) -> scrape_core::DecodeOptions<'_> {
        let mut decode = scrape_core::DecodeOptions::new();
        if let Some(label) = &self.label {
            decode = decode.label(label);
        }
        if let Some(fallback) = &self.fallback {
            decode = decode.fallback(fallback);
        }
        decode
    }
}

/// Reads a `Uint8Array` argument.
///
/// Taken untyped, because the generated glue would read any array-like value as bytes.
///
/// # Errors
///
/// Returns a `TypeError` naming the parameter if the value is not a `Uint8Array`.
pub fn bytes_arg(value: &JsValue, name: &str) -> Result<Vec<u8>, JsValue> {
    value
        .dyn_ref::<Uint8Array>()
        .map(Uint8Array::to_vec)
        .ok_or_else(|| type_error(&format!("{name}: Uint8Array expected")))
}

/// Runs `extract` with the core form of an optional `TextOptions` argument.
///
/// # Errors
///
/// Returns a `TypeError` if the argument or a property has the wrong type.
pub fn extract_text(
    options: JsValue,
    extract: impl FnOnce(&scrape_core::TextOptions<'_>) -> String,
) -> Result<String, JsValue> {
    let options = Options::from_arg(options, "options")?;
    let separator = options.string("separator")?.unwrap_or_default();
    let core = scrape_core::TextOptions::new()
        .separator(&separator)
        .strip(options.flag("strip")?.unwrap_or_default());
    Ok(extract(&core))
}
