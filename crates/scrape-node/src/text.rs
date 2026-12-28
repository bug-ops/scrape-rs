//! Options of text extraction.

use napi::bindgen_prelude::*;
use napi_derive::napi;

use crate::config::options_from_arg;

/// How `getText` joins the pieces of text.
///
/// @example
/// ```javascript
/// const soup = new Soup("<ul>\n <li> one <b>x</b></li>\n <li></li>\n</ul>");
/// soup.getText({ separator: "|", strip: true }); // "one|x"
/// ```
#[napi(object)]
#[derive(Debug, Clone, Default)]
pub struct TextOptions {
    /// Text put between two pieces. Default: ""
    pub separator: Option<String>,

    /// Trim each piece and skip the empty ones. Default: false
    pub strip: Option<bool>,
}

/// Runs `extract` with the core form of an optional `TextOptions` argument.
pub fn extract_text(
    arg: Option<Unknown<'_>>,
    extract: impl FnOnce(&scrape_core::TextOptions<'_>) -> String,
) -> Result<String> {
    let options: TextOptions = options_from_arg(arg, "options")?;
    let separator = options.separator.unwrap_or_default();
    let core = scrape_core::TextOptions::new()
        .separator(&separator)
        .strip(options.strip.unwrap_or_default());
    Ok(extract(&core))
}
