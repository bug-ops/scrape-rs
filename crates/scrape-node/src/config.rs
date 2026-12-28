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
///   includeComments: false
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
}

/// napi reads a `u32` by wrapping, so the depth arrives as a number and is checked here.
fn checked_depth(value: f64) -> Result<u32> {
    if value.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&value) {
        return Err(Error::new(
            Status::InvalidArg,
            "maxDepth: expected an integer from 0 to 4294967295",
        ));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be an integer in the u32 range"
    )]
    let depth = value as u32;
    Ok(depth)
}

impl SoupConfig {
    /// Converts an optional config argument to the core configuration.
    ///
    /// The argument is taken untyped, because napi reads properties from any value and would
    /// accept a number or a string as an empty config.
    ///
    /// # Errors
    ///
    /// Returns an error if the argument is not an object or a property has a rejected value.
    pub fn core_from_arg(arg: Option<Unknown<'_>>) -> Result<scrape_core::SoupConfig> {
        let Some(value) = arg else {
            return Self::default().to_core();
        };
        if value.get_type()? != ValueType::Object {
            return Err(Error::new(Status::InvalidArg, "config: object expected"));
        }
        Self::from_unknown(value)?.to_core()
    }

    /// Convert to core SoupConfig.
    ///
    /// # Errors
    ///
    /// Returns an error if `max_depth` is not an integer in the `u32` range.
    pub fn to_core(&self) -> Result<scrape_core::SoupConfig> {
        let max_depth = self.max_depth.map(checked_depth).transpose()?.unwrap_or(512);
        Ok(scrape_core::SoupConfig::builder()
            .max_depth(max_depth as usize)
            .strict_mode(self.strict_mode.unwrap_or(false))
            .preserve_whitespace(self.preserve_whitespace.unwrap_or(false))
            .include_comments(self.include_comments.unwrap_or(false))
            .build())
    }
}
