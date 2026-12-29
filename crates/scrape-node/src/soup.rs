//! Node.js wrapper for Soup document.

#![expect(clippy::needless_pass_by_value, reason = "napi extracts arguments by value")]

use std::sync::Arc;

use napi::bindgen_prelude::*;
use napi_derive::napi;
use scrape_core::Soup as CoreSoup;

use crate::{
    config::{SoupConfig, options_from_arg},
    encoding::{DecodeOptions, EncodingReport},
    error::{IntoNapiError, require_new},
    selector::CompiledSelector,
    tag::Tag,
    text::extract_text,
};

/// A parsed HTML document.
///
/// @example
/// ```javascript
/// import { Soup } from '@fast-scrape/node';
///
/// const soup = new Soup("<div>Hello</div>");
/// const div = soup.find("div");
/// console.log(div.text); // "Hello"
/// ```
#[napi]
pub struct Soup {
    pub(crate) inner: Arc<CoreSoup>,
    /// Set for byte input only.
    encoding: Option<scrape_core::EncodingReport>,
}

#[napi]
impl Soup {
    /// Parse an HTML string into a Soup document.
    ///
    /// @param html - HTML string to parse
    /// @param config - Optional parsing configuration
    ///
    /// # Errors
    ///
    /// Returns an error if the document fails to parse.
    #[napi(constructor)]
    pub fn new(
        env: Env,
        this: This<'_>,
        html: String,
        #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
    ) -> Result<Self> {
        require_new::<Self>(env, &this, "Soup")?;
        parse_document(&html, SoupConfig::core_from_arg(config)?).map(Self::from_core)
    }

    /// Parse HTML from a file.
    ///
    /// @param path - Path to the HTML file
    /// @param config - Optional parsing configuration
    /// @returns A new Soup instance
    /// @throws Error if the file cannot be read
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or fails to parse.
    #[napi(factory)]
    pub fn from_file(
        path: String,
        #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
    ) -> Result<Self> {
        let core_config = SoupConfig::core_from_arg(config)?;
        parse_document(&read_file(&path)?, core_config).map(Self::from_core)
    }

    /// Parse HTML from bytes, detecting their encoding.
    ///
    /// The encoding is chosen by the first rule that applies: byte order mark,
    /// `options.encoding`, `meta` declaration in the first 1024 bytes, `options.fallback`.
    ///
    /// @param data - Bytes of the document
    /// @param options - Optional decoding hints
    /// @param config - Optional parsing configuration
    /// @returns A new Soup instance whose `encoding` says how the bytes were decoded
    ///
    /// @example
    /// ```javascript
    /// const soup = Soup.fromBytes(body, { encoding: "windows-1251" });
    /// console.log(soup.encoding.name, soup.encoding.source); // "windows-1251" "caller"
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if an argument is rejected or the document fails to parse.
    #[napi(factory, js_name = "fromBytes")]
    pub fn from_bytes(
        #[napi(ts_arg_type = "Buffer")] data: Unknown<'_>,
        #[napi(ts_arg_type = "DecodeOptions | undefined | null")] options: Option<Unknown<'_>>,
        #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
    ) -> Result<Self> {
        let options: DecodeOptions = options_from_arg(options, "options")?;
        let core_config = SoupConfig::core_from_arg(config)?;
        // Read after the options, whose getters can detach the buffer, and copied, because a
        // worker can write to a shared one while it is being decoded.
        let data = Buffer::from_unknown(data)?.to_vec();

        let decoded = CoreSoup::parse_bytes(&data, &options.to_core(), core_config)
            .map_err(IntoNapiError::into_napi_error)?;
        Ok(Self::from_decoded(decoded))
    }

    /// Parse an HTML fragment from bytes, detecting their encoding.
    ///
    /// @param data - Bytes of the fragment
    /// @param options - Optional decoding hints, as for `fromBytes`
    /// @param context - Optional context element name (default: "body")
    /// @param config - Optional parsing configuration
    /// @returns A new Soup instance whose `encoding` says how the bytes were decoded
    ///
    /// # Errors
    ///
    /// Returns an error if an argument is rejected or the fragment fails to parse.
    // ASSUMPTION: the plan fixes no place for `context`; core argument order, as in WASM.
    #[napi(factory, js_name = "parseFragmentBytes")]
    pub fn parse_fragment_bytes(
        #[napi(ts_arg_type = "Buffer")] data: Unknown<'_>,
        #[napi(ts_arg_type = "DecodeOptions | undefined | null")] options: Option<Unknown<'_>>,
        context: Option<String>,
        #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
    ) -> Result<Self> {
        let options: DecodeOptions = options_from_arg(options, "options")?;
        let core_config = SoupConfig::core_from_arg(config)?;
        let data = Buffer::from_unknown(data)?.to_vec();
        let ctx = context.as_deref().unwrap_or("body");

        let decoded = CoreSoup::parse_fragment_bytes(&data, &options.to_core(), ctx, core_config)
            .map_err(IntoNapiError::into_napi_error)?;
        Ok(Self::from_decoded(decoded))
    }

    /// Parse an XML document; names and their case are kept as written.
    ///
    /// @param xml - XML string to parse
    /// @param config - Optional parsing configuration. In strict mode malformed input is an
    ///   error; otherwise the parser recovers
    /// @returns A new Soup instance
    ///
    /// # Errors
    ///
    /// Returns an error if nesting exceeds `maxDepth`, or in strict mode on malformed input.
    #[napi(factory, js_name = "parseXml")]
    pub fn parse_xml(
        xml: String,
        #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
    ) -> Result<Self> {
        let core_config = SoupConfig::core_from_arg(config)?;
        CoreSoup::parse_xml(&xml, core_config)
            .map(Self::from_core)
            .map_err(IntoNapiError::into_napi_error)
    }

    /// Get how the document was decoded.
    ///
    /// @returns The report for a document parsed from bytes, otherwise null
    #[napi(getter)]
    pub fn encoding(&self) -> Option<EncodingReport> {
        self.encoding.map(EncodingReport::from)
    }

    /// Get the text of the document with a separator and per-piece stripping.
    ///
    /// @param options - `separator` and `strip`; without them the result equals `text`
    /// @returns The joined text
    ///
    /// # Errors
    ///
    /// Returns an error if the options are rejected.
    #[napi(js_name = "getText")]
    pub fn get_text(
        &self,
        #[napi(ts_arg_type = "TextOptions | undefined | null")] options: Option<Unknown<'_>>,
    ) -> Result<String> {
        extract_text(options, |options| self.inner.text_with(options))
    }

    /// Find the first element matching a CSS selector.
    ///
    /// @param selector - CSS selector string
    /// @returns The first matching Tag, or null if not found
    /// @throws Error if the selector syntax is invalid
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    #[napi]
    pub fn find(&self, selector: String) -> Result<Option<Tag>> {
        self.inner
            .find(&selector)
            .map_err(IntoNapiError::into_napi_error)
            .map(|opt| opt.map(|tag| Tag::new(Arc::clone(&self.inner), tag.node_id())))
    }

    /// Find all elements matching a CSS selector.
    ///
    /// @param selector - CSS selector string
    /// @returns Array of matching Tag instances
    /// @throws Error if the selector syntax is invalid
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    #[napi(js_name = "findAll")]
    pub fn find_all(&self, selector: String) -> Result<Vec<Tag>> {
        self.inner.find_all(&selector).map_err(IntoNapiError::into_napi_error).map(|tags| {
            tags.into_iter().map(|tag| Tag::new(Arc::clone(&self.inner), tag.node_id())).collect()
        })
    }

    /// Find all elements matching a CSS selector (alias for findAll).
    ///
    /// @param selector - CSS selector string
    /// @returns Array of matching Tag instances
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    #[napi]
    pub fn select(&self, selector: String) -> Result<Vec<Tag>> {
        self.find_all(selector)
    }

    /// Get the root element of the document.
    ///
    /// @returns The root Tag (usually `<html>`), or null for empty documents
    #[napi(getter)]
    pub fn root(&self) -> Option<Tag> {
        self.inner.root().map(|tag| Tag::new(Arc::clone(&self.inner), tag.node_id()))
    }

    /// Get the document title.
    ///
    /// @returns The title text, or null if no `<title>` element exists
    #[napi(getter)]
    pub fn title(&self) -> Option<String> {
        self.inner.title()
    }

    /// Get the text content of the entire document.
    ///
    /// @returns All text content with HTML tags stripped
    #[napi(getter)]
    pub fn text(&self) -> String {
        self.inner.text()
    }

    /// Get the HTML representation of the document.
    ///
    /// @returns The document as an HTML string
    #[napi(js_name = "toHtml")]
    pub fn to_html(&self) -> String {
        self.inner.to_html()
    }

    /// Get the number of nodes in the document.
    #[napi(getter)]
    pub fn length(&self) -> u32 {
        u32::try_from(self.inner.document().len()).unwrap_or(u32::MAX)
    }

    // ==================== Compiled Selector Methods ====================

    /// Find the first element matching a compiled selector.
    ///
    /// @param selector - A compiled CSS selector
    /// @returns The first matching Tag, or null if not found
    #[napi(js_name = "findCompiled")]
    pub fn find_compiled(&self, selector: &CompiledSelector) -> Option<Tag> {
        self.inner
            .find_compiled(&selector.inner)
            .map(|tag| Tag::new(Arc::clone(&self.inner), tag.node_id()))
    }

    /// Find all elements matching a compiled selector.
    ///
    /// @param selector - A compiled CSS selector
    /// @returns Array of matching Tag instances
    #[napi(js_name = "selectCompiled")]
    pub fn select_compiled(&self, selector: &CompiledSelector) -> Vec<Tag> {
        self.inner
            .select_compiled(&selector.inner)
            .into_iter()
            .map(|tag| Tag::new(Arc::clone(&self.inner), tag.node_id()))
            .collect()
    }

    // ==================== Fragment Parsing ====================

    /// Parse an HTML fragment without html/body wrapper.
    ///
    /// @param html - HTML fragment string to parse
    /// @param context - Optional context element name (default: "body")
    /// @param config - Optional parsing configuration
    /// @returns A new Soup instance containing the fragment
    ///
    /// @example
    /// ```javascript
    /// import { Soup } from '@fast-scrape/node';
    ///
    /// // Parse without wrapper
    /// const soup = Soup.parseFragment("<div>A</div><div>B</div>");
    /// const divs = soup.findAll("div");
    /// console.log(divs.length); // 2
    ///
    /// // Parse with td context
    /// const tdSoup = Soup.parseFragment("<td>Cell</td>", "tr");
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if the document fails to parse.
    #[napi(factory, js_name = "parseFragment")]
    pub fn parse_fragment(
        html: String,
        context: Option<String>,
        #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
    ) -> Result<Self> {
        let core_config = SoupConfig::core_from_arg(config)?;
        let ctx = context.as_deref().unwrap_or("body");

        let soup = CoreSoup::parse_fragment_with_config(&html, ctx, core_config)
            .map_err(IntoNapiError::into_napi_error)?;
        Ok(Self::from_core(soup))
    }

    // ==================== Extraction Methods ====================

    /// Extract text content from all elements matching a selector.
    ///
    /// @param selector - CSS selector string
    /// @returns Array of text content strings
    /// @throws Error if the selector syntax is invalid
    ///
    /// @example
    /// ```javascript
    /// const soup = new Soup("<div>A</div><div>B</div>");
    /// const texts = soup.selectText("div");
    /// // texts: ["A", "B"]
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    #[napi(js_name = "selectText")]
    pub fn select_text(&self, selector: String) -> Result<Vec<String>> {
        self.inner.select_text(&selector).map_err(IntoNapiError::into_napi_error)
    }

    /// Extract attribute values from all elements matching a selector.
    ///
    /// @param selector - CSS selector string
    /// @param attr - Attribute name to extract
    /// @returns Array of attribute values (null if attribute is missing)
    /// @throws Error if the selector syntax is invalid
    ///
    /// @example
    /// ```javascript
    /// const soup = new Soup("<a href='/a'>A</a><a href='/b'>B</a><a>C</a>");
    /// const hrefs = soup.selectAttr("a", "href");
    /// // hrefs: ["/a", "/b", null]
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    #[napi(js_name = "selectAttr")]
    pub fn select_attr(&self, selector: String, attr: String) -> Result<Vec<Option<String>>> {
        self.inner.select_attr(&selector, &attr).map_err(IntoNapiError::into_napi_error)
    }
}

impl Soup {
    pub(crate) fn from_core(soup: CoreSoup) -> Self {
        Self { inner: Arc::new(soup), encoding: None }
    }

    /// Wraps a document that was decoded from bytes.
    pub(crate) fn from_decoded((soup, report): (CoreSoup, scrape_core::EncodingReport)) -> Self {
        Self { inner: Arc::new(soup), encoding: Some(report) }
    }
}

/// Parses a document for the sync and the promise-returning functions.
pub fn parse_document(html: &str, config: scrape_core::SoupConfig) -> Result<CoreSoup> {
    CoreSoup::parse_with_config(html, config).map_err(IntoNapiError::into_napi_error)
}

/// Reads an input file for the sync and the promise-returning functions.
pub fn read_file(path: &str) -> Result<String> {
    std::fs::read_to_string(path).map_err(IntoNapiError::into_napi_error)
}
