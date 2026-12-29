//! Configuration options for HTML parsing.

use wasm_bindgen::prelude::*;

use crate::error::{range_error, type_error};

/// Configuration options for HTML parsing.
///
/// All options have sensible defaults. Use setters to customize behavior.
///
/// @example
/// ```javascript
/// const config = new SoupConfig();
/// config.maxDepth = 256;
/// config.strictMode = true;
/// const soup = new Soup("<div>Hello</div>", config);
/// ```
#[wasm_bindgen]
#[derive(Debug, Clone, Default)]
pub struct SoupConfig {
    core: scrape_core::SoupConfig,
}

#[wasm_bindgen]
extern "C" {
    /// A config argument, read through its properties so that the caller keeps the object.
    #[wasm_bindgen(typescript_type = "SoupConfig")]
    pub type SoupConfigLike;

    #[wasm_bindgen(method, getter, structural, catch, js_name = "maxDepth")]
    fn max_depth_value(this: &SoupConfigLike) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, getter, structural, catch, js_name = "strictMode")]
    fn strict_mode_value(this: &SoupConfigLike) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, getter, structural, catch, js_name = "preserveWhitespace")]
    fn preserve_whitespace_value(this: &SoupConfigLike) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, getter, structural, catch, js_name = "includeComments")]
    fn include_comments_value(this: &SoupConfigLike) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, getter, structural, catch, js_name = "maxAttributes")]
    fn max_attributes_value(this: &SoupConfigLike) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, getter, structural, catch, js_name = "maxExtraNodes")]
    fn max_extra_nodes_value(this: &SoupConfigLike) -> Result<JsValue, JsValue>;
}

/// Reads an integer option, because the generated glue would wrap a number out of range.
pub fn u32_from_js(value: &JsValue, name: &str) -> Result<u32, JsValue> {
    let number = value.as_f64().ok_or_else(|| type_error(&format!("{name}: number expected")))?;
    if number.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&number) {
        return Err(range_error(&format!("{name}: expected an integer from 0 to 4294967295")));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be an integer in the u32 range"
    )]
    let integer = number as u32;
    Ok(integer)
}

/// Reads a boolean option.
pub fn flag_from_js(value: &JsValue, name: &str) -> Result<bool, JsValue> {
    value.as_bool().ok_or_else(|| type_error(&format!("{name}: boolean expected")))
}

#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
impl SoupConfig {
    /// Creates a new configuration with default values.
    ///
    /// Default values:
    /// - maxDepth: 512
    /// - strictMode: false
    /// - preserveWhitespace: false
    /// - includeComments: false
    /// - maxAttributes: 1024
    /// - maxExtraNodes: 100000
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Maximum nesting depth for DOM tree.
    #[wasm_bindgen(getter, js_name = "maxDepth")]
    pub fn max_depth(&self) -> u32 {
        u32::try_from(self.core.max_depth).unwrap_or(u32::MAX)
    }

    /// Sets the maximum nesting depth.
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` for a value that is not a number, and a `RangeError` for a number
    /// that is not an integer in the `u32` range.
    #[wasm_bindgen(setter, js_name = "maxDepth")]
    pub fn set_max_depth(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] value: JsValue,
    ) -> Result<(), JsValue> {
        self.core.max_depth = u32_from_js(&value, "maxDepth")? as usize;
        Ok(())
    }

    /// Enable strict parsing mode (fail on malformed HTML).
    #[wasm_bindgen(getter, js_name = "strictMode")]
    pub fn strict_mode(&self) -> bool {
        self.core.strict_mode
    }

    /// Sets strict parsing mode.
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` for a value that is not a boolean.
    #[wasm_bindgen(setter, js_name = "strictMode")]
    pub fn set_strict_mode(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "boolean")] value: JsValue,
    ) -> Result<(), JsValue> {
        self.core.strict_mode = flag_from_js(&value, "strictMode")?;
        Ok(())
    }

    /// Preserve whitespace-only text nodes.
    #[wasm_bindgen(getter, js_name = "preserveWhitespace")]
    pub fn preserve_whitespace(&self) -> bool {
        self.core.preserve_whitespace
    }

    /// Sets whitespace preservation.
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` for a value that is not a boolean.
    #[wasm_bindgen(setter, js_name = "preserveWhitespace")]
    pub fn set_preserve_whitespace(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "boolean")] value: JsValue,
    ) -> Result<(), JsValue> {
        self.core.preserve_whitespace = flag_from_js(&value, "preserveWhitespace")?;
        Ok(())
    }

    /// Include comment nodes in DOM.
    #[wasm_bindgen(getter, js_name = "includeComments")]
    pub fn include_comments(&self) -> bool {
        self.core.include_comments
    }

    /// Sets comment inclusion.
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` for a value that is not a boolean.
    #[wasm_bindgen(setter, js_name = "includeComments")]
    pub fn set_include_comments(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "boolean")] value: JsValue,
    ) -> Result<(), JsValue> {
        self.core.include_comments = flag_from_js(&value, "includeComments")?;
        Ok(())
    }

    /// Maximum number of attributes on one tag of HTML input.
    #[wasm_bindgen(getter, js_name = "maxAttributes")]
    pub fn max_attributes(&self) -> u32 {
        u32::try_from(self.core.max_attributes).unwrap_or(u32::MAX)
    }

    /// Sets the maximum number of attributes on one tag.
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` for a value that is not a number, and a `RangeError` for a number
    /// that is not an integer in the `u32` range.
    #[wasm_bindgen(setter, js_name = "maxAttributes")]
    pub fn set_max_attributes(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] value: JsValue,
    ) -> Result<(), JsValue> {
        self.core.max_attributes = u32_from_js(&value, "maxAttributes")? as usize;
        Ok(())
    }

    /// Number of nodes an HTML parse may create beyond what the input accounts for.
    #[wasm_bindgen(getter, js_name = "maxExtraNodes")]
    pub fn max_extra_nodes(&self) -> u32 {
        u32::try_from(self.core.max_extra_nodes).unwrap_or(u32::MAX)
    }

    /// Sets the number of nodes a parse may create beyond what the input accounts for.
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` for a value that is not a number, and a `RangeError` for a number
    /// that is not an integer in the `u32` range.
    #[wasm_bindgen(setter, js_name = "maxExtraNodes")]
    pub fn set_max_extra_nodes(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number")] value: JsValue,
    ) -> Result<(), JsValue> {
        self.core.max_extra_nodes = u32_from_js(&value, "maxExtraNodes")? as usize;
        Ok(())
    }
}

/// Stores one config property through the checks of its setter.
type Setter = fn(&mut SoupConfig, JsValue) -> Result<(), JsValue>;

impl SoupConfig {
    /// Converts an optional config argument to the core configuration.
    ///
    /// A missing argument and a missing property both mean the default.
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` if the argument is not an object, the error of the property's setter
    /// if a property has a rejected value, and the thrown value if a property cannot be read.
    pub(crate) fn core_from_arg(
        arg: Option<SoupConfigLike>,
    ) -> Result<scrape_core::SoupConfig, JsValue> {
        let mut config = Self::default();
        if let Some(like) = arg {
            if !AsRef::<JsValue>::as_ref(&like).is_object() {
                return Err(type_error("config: object expected"));
            }
            let properties: [(JsValue, Setter); 6] = [
                (like.max_depth_value()?, Self::set_max_depth),
                (like.strict_mode_value()?, Self::set_strict_mode),
                (like.preserve_whitespace_value()?, Self::set_preserve_whitespace),
                (like.include_comments_value()?, Self::set_include_comments),
                (like.max_attributes_value()?, Self::set_max_attributes),
                (like.max_extra_nodes_value()?, Self::set_max_extra_nodes),
            ];
            for (value, set) in properties {
                if !value.is_undefined() {
                    set(&mut config, value)?;
                }
            }
        }
        Ok(config.to_core())
    }

    /// Converts to core SoupConfig.
    #[must_use]
    pub fn to_core(&self) -> scrape_core::SoupConfig {
        self.core.clone()
    }
}
