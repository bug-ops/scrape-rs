//! Configuration options for HTML parsing.

use napi::{ValueType, bindgen_prelude::*};
use napi_derive::napi;

/// Configuration options for HTML parsing.
///
/// @example
/// ```javascript
/// const config = {
///   maxDepth: 256,
///   strictMode: false,
///   preserveWhitespace: false,
///   includeComments: false,
///   maxAttributes: 1024,
///   maxExtraNodes: 100000
/// };
/// const soup = new Soup("<div>Hello</div>", config);
/// ```
#[napi(object)]
#[derive(Debug, Clone, Default)]
pub struct SoupConfig {
    /// Maximum nesting depth for DOM tree, an integer from 0 to 4294967295. Default: 512
    pub max_depth: Option<f64>,

    /// Enable strict parsing mode. Default: false
    pub strict_mode: Option<bool>,

    /// Preserve whitespace-only text nodes. Default: false
    pub preserve_whitespace: Option<bool>,

    /// Include comment nodes in DOM. Default: false
    pub include_comments: Option<bool>,

    /// Maximum number of attributes on one tag of HTML input, an integer from 0 to 4294967295.
    /// Default: 1024
    pub max_attributes: Option<f64>,

    /// Number of nodes an HTML parse may create beyond what the input accounts for, an integer
    /// from 0 to 4294967295. Default: 100000
    pub max_extra_nodes: Option<f64>,
}

/// napi reads a `u32` by wrapping, so integer options arrive as numbers and are checked here.
pub fn checked_u32(value: f64, name: &str) -> Result<u32> {
    if value.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&value) {
        return Err(Error::new(
            Status::InvalidArg,
            format!("{name}: expected an integer from 0 to 4294967295"),
        ));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be an integer in the u32 range"
    )]
    let integer = value as u32;
    Ok(integer)
}

/// Reads an optional options object; a missing argument is the default.
///
/// The argument is taken untyped, because napi reads properties from any value and would accept
/// a number or a string as an empty object.
pub fn options_from_arg<T: FromNapiValue + Default>(
    arg: Option<Unknown<'_>>,
    name: &str,
) -> Result<T> {
    let Some(value) = arg else {
        return Ok(T::default());
    };
    if value.get_type()? != ValueType::Object {
        return Err(Error::new(Status::InvalidArg, format!("{name}: object expected")));
    }
    T::from_unknown(value)
}

impl SoupConfig {
    /// Converts an optional config argument to the core configuration.
    ///
    /// # Errors
    ///
    /// Returns an error if the argument is not an object or a property has a rejected value.
    pub fn core_from_arg(arg: Option<Unknown<'_>>) -> Result<scrape_core::SoupConfig> {
        options_from_arg::<Self>(arg, "config")?.to_core()
    }

    /// Lays the given properties over the default core configuration.
    ///
    /// # Errors
    ///
    /// Returns an error if a limit is not an integer in the `u32` range.
    pub fn to_core(&self) -> Result<scrape_core::SoupConfig> {
        let mut config = scrape_core::SoupConfig::default();
        if let Some(depth) = self.max_depth {
            config.max_depth = checked_u32(depth, "maxDepth")? as usize;
        }
        if let Some(strict) = self.strict_mode {
            config.strict_mode = strict;
        }
        if let Some(preserve) = self.preserve_whitespace {
            config.preserve_whitespace = preserve;
        }
        if let Some(include) = self.include_comments {
            config.include_comments = include;
        }
        if let Some(max) = self.max_attributes {
            config.max_attributes = checked_u32(max, "maxAttributes")? as usize;
        }
        if let Some(max) = self.max_extra_nodes {
            config.max_extra_nodes = checked_u32(max, "maxExtraNodes")? as usize;
        }
        Ok(config)
    }
}
