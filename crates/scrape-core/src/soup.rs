//! Main document container type.
//!
//! The [`Soup`] struct is the primary entry point for parsing and querying HTML documents.

#[cfg(feature = "encoding")]
use crate::encoding::{self, DecodeOptions, EncodingReport};
use crate::{
    Result, SoupConfig, Tag, TextOptions,
    dom::{Document, Namespace, NodeKind},
    parser::{Html5everParser, ParseResult, is_html_whitespace},
    query::{
        CompiledSelector, QueryResult, find, find_all, find_all_compiled, find_compiled,
        select_attr, select_text,
    },
    serialize::collect_text,
};

/// A parsed HTML document.
///
/// `Soup` is the main entry point for parsing and querying HTML documents.
/// It provides methods for finding elements by CSS selector or tag name.
///
/// # Examples
///
/// ## Basic Parsing
///
/// ```rust
/// use scrape_core::Soup;
///
/// let html = "<html><body><h1>Hello, World!</h1></body></html>";
/// let soup = Soup::parse(html);
///
/// if let Ok(Some(h1)) = soup.find("h1") {
///     assert_eq!(h1.text(), "Hello, World!");
/// }
/// ```
///
/// ## CSS Selectors
///
/// ```rust
/// use scrape_core::Soup;
///
/// let html = r#"
///     <div class="container">
///         <span class="item">One</span>
///         <span class="item">Two</span>
///     </div>
/// "#;
/// let soup = Soup::parse(html);
///
/// let items = soup.select("div.container > span.item").unwrap();
/// assert_eq!(items.len(), 2);
/// ```
#[derive(Debug)]
pub struct Soup {
    document: Document,
}

impl Soup {
    /// Parses an HTML string into a `Soup` document.
    ///
    /// This uses the default configuration and never fails: input that passes a limit of it
    /// ([`max_depth`](SoupConfig::max_depth), [`max_attributes`](SoupConfig::max_attributes) or
    /// [`max_extra_nodes`](SoupConfig::max_extra_nodes)) yields an empty document. Use
    /// [`Soup::parse_with_config`] to observe that error.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<html><body>Hello</body></html>");
    /// ```
    #[must_use]
    pub fn parse(html: &str) -> Self {
        Self::parse_with_config(html, SoupConfig::default()).unwrap_or_else(|_| Self::empty())
    }

    /// Parses an HTML string with custom configuration.
    ///
    /// Empty or whitespace-only input yields an empty document.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError::MaxDepthExceeded`](crate::ParseError::MaxDepthExceeded) if nesting
    /// exceeds `config.max_depth`,
    /// [`ParseError::TooManyAttributes`](crate::ParseError::TooManyAttributes) if a tag has more
    /// than `config.max_attributes` attributes,
    /// [`ParseError::TooManyNodes`](crate::ParseError::TooManyNodes) if the tree grows past what
    /// the input accounts for by more than `config.max_extra_nodes`, and
    /// [`ParseError::MalformedHtml`](crate::ParseError::MalformedHtml) if `config.strict_mode`
    /// is set and the input is malformed.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use std::assert_matches;
    ///
    /// use scrape_core::{ParseError, Soup, SoupConfig};
    ///
    /// let config = SoupConfig::builder().max_depth(2).build();
    /// let result = Soup::parse_with_config("<div><div>deep</div></div>", config);
    /// assert_matches!(result, Err(ParseError::MaxDepthExceeded { .. }));
    /// ```
    #[expect(
        clippy::needless_pass_by_value,
        reason = "owned configuration is the public signature"
    )]
    pub fn parse_with_config(html: &str, config: SoupConfig) -> ParseResult<Self> {
        if is_html_whitespace(html) {
            return Ok(Self::empty());
        }
        let estimated_nodes = estimate_node_count(html);
        let document =
            Html5everParser.parse_with_config_and_capacity(html, &config, estimated_nodes)?;
        Ok(Self { document })
    }

    /// Decodes `bytes` and parses the document.
    ///
    /// The encoding comes from a byte order mark, else from the label in `options`, else from a
    /// `meta` element in the first 1024 bytes, else from the fallback; see [`DecodeOptions`].
    /// Malformed input becomes U+FFFD. The document equals the one
    /// [`parse_with_config`](Self::parse_with_config) builds from the decoded text.
    ///
    /// # Errors
    ///
    /// Same as [`Soup::parse_with_config`].
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::{DecodeOptions, Soup, SoupConfig};
    ///
    /// let bytes = b"<meta charset=windows-1251><h1>\xcf\xf0\xe8</h1>";
    /// let (soup, report) = Soup::parse_bytes(bytes, &DecodeOptions::new(), SoupConfig::default())?;
    ///
    /// assert_eq!(report.name, "windows-1251");
    /// assert_eq!(soup.text(), "\u{41f}\u{440}\u{438}");
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    #[cfg(feature = "encoding")]
    pub fn parse_bytes(
        bytes: &[u8],
        options: &DecodeOptions<'_>,
        config: SoupConfig,
    ) -> ParseResult<(Self, EncodingReport)> {
        let (text, report) = encoding::decode(bytes, options);
        Ok((Self::parse_with_config(&text, config)?, report))
    }

    /// Parses an XML document, such as a sitemap, a feed or an SVG file.
    ///
    /// Element and attribute names, prefixes, `xmlns` declarations and case are kept as written,
    /// in the namespace [`Namespace::Xml`](crate::Namespace::Xml). The XML declaration, the
    /// doctype and processing instructions are dropped, and entities that a DTD declares are never
    /// expanded: an unknown entity such as `&nbsp;` stays as written. Text, CDATA sections and
    /// references form one text node. Blank input yields an empty document.
    /// [`SoupConfig::preserve_whitespace`] and [`SoupConfig::include_comments`] apply as for HTML.
    ///
    /// Selectors compare names ignoring ASCII case, and a prefix is written `media\:title`.
    /// `:root` is the document element. The link and form state pseudo-classes, `:lang()` and
    /// [`title`](Self::title) never match. [`to_html`](Self::to_html) writes XML without a
    /// declaration and with explicit end tags, which need not equal the input byte for byte.
    ///
    /// **Do not insert that output into an HTML page**, even for input you consider harmless to
    /// XML. HTML ends the comment `<!--> <img src=x onerror=alert(1)> -->` at `<!-->`, and the
    /// recovery keeps element names that an HTML parser reads as tags with attributes.
    ///
    /// With [`SoupConfig::strict_mode`] the first malformation is an error. Without it the parser
    /// recovers:
    ///
    /// | Input | Result |
    /// |---|---|
    /// | `&` that starts no reference, or a reference to a character XML forbids | kept as text |
    /// | `<` that starts no tag, comment or the like, as in `1 < 2` or `<3` | kept as text |
    /// | End tag of an open ancestor | closes every element down to it |
    /// | End tag without an open element | ignored |
    /// | Unquoted or valueless attribute | the value as written, or empty |
    /// | Repeated attribute | the first wins |
    /// | Elements open at the end | closed |
    /// | Unfinished tag, comment or CDATA section | ends the input |
    /// | Text or elements after the root element | ignored |
    ///
    /// # Errors
    ///
    /// Returns [`ParseError::MaxDepthExceeded`](crate::ParseError::MaxDepthExceeded) if nesting
    /// exceeds `config.max_depth`, and
    /// [`ParseError::MalformedXml`](crate::ParseError::MalformedXml) if `config.strict_mode` is
    /// set and the input is malformed.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::{Soup, SoupConfig};
    ///
    /// let feed = r#"<rss><item><title><![CDATA[a < b]]></title></item></rss>"#;
    /// let soup = Soup::parse_xml(feed, SoupConfig::default())?;
    ///
    /// assert_eq!(soup.select_text("item > title")?, ["a < b"]);
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    #[cfg(feature = "xml")]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "owned configuration is the public signature"
    )]
    pub fn parse_xml(xml: &str, config: SoupConfig) -> ParseResult<Self> {
        let xml = xml.trim_prefix('\u{feff}');
        if is_html_whitespace(xml) {
            return Ok(Self::empty());
        }
        let document =
            crate::parser::xml::parse_xml_document(xml, &config, estimate_node_count(xml))?;
        Ok(Self { document })
    }

    fn empty() -> Self {
        Self { document: Document::default() }
    }

    /// Returns a reference to the underlying document.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Parses HTML from a file.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Io`](crate::Error::Io) if the file cannot be read, and
    /// [`Error::Parse`](crate::Error::Parse) if its content passes a limit of the default
    /// [`SoupConfig`]: nesting depth, attributes per tag or extra nodes.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use std::path::Path;
    ///
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::from_file(Path::new("index.html")).unwrap();
    /// ```
    pub fn from_file(path: &std::path::Path) -> Result<Self> {
        let html = std::fs::read_to_string(path)?;
        Ok(Self::parse_with_config(&html, SoupConfig::default())?)
    }

    /// Parses an HTML fragment without wrapping in html/body tags.
    ///
    /// Unlike [`Soup::parse`], this does not wrap content in `<html><body>` structure.
    /// The fragment is parsed as if it appeared inside a `<body>` element.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse_fragment("<span>A</span><span>B</span>");
    /// let spans = soup.find_all("span").unwrap();
    /// assert_eq!(spans.len(), 2);
    /// ```
    #[must_use]
    pub fn parse_fragment(html: &str) -> Self {
        Self::parse_fragment_with_context(html, "body")
    }

    /// Parses an HTML fragment with a custom context element.
    ///
    /// The context element determines parsing behavior:
    /// - `"body"`: Standard HTML elements (default)
    /// - `"table"`: Allows tr/td without explicit tbody
    /// - `"tbody"`: Allows tr directly
    ///
    /// Text parsed in a raw-text context such as `"script"` or `"style"` is serialized escaped.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse_fragment_with_context("<tr><td>A</td></tr>", "tbody");
    /// let tr = soup.find("tr").unwrap();
    /// assert!(tr.is_some());
    /// ```
    #[must_use]
    pub fn parse_fragment_with_context(html: &str, context: &str) -> Self {
        Self::parse_fragment_with_config(html, context, SoupConfig::default())
            .unwrap_or_else(|_| Self::empty())
    }

    /// Parses an HTML fragment with custom context and configuration.
    ///
    /// Empty or whitespace-only input yields an empty document.
    ///
    /// # Errors
    ///
    /// Same as [`Soup::parse_with_config`].
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::{Soup, SoupConfig};
    ///
    /// let config = SoupConfig::builder().strict_mode(true).build();
    /// let soup = Soup::parse_fragment_with_config("<p>x</p>", "body", config).unwrap();
    /// assert!(soup.find("p").unwrap().is_some());
    /// ```
    #[expect(
        clippy::needless_pass_by_value,
        reason = "owned configuration is the public signature"
    )]
    pub fn parse_fragment_with_config(
        html: &str,
        context: &str,
        config: SoupConfig,
    ) -> ParseResult<Self> {
        if is_html_whitespace(html) {
            return Ok(Self::empty());
        }
        let document = crate::parser::fragment::parse_fragment_impl(html, context, &config)?;
        Ok(Self { document })
    }

    /// Decodes `bytes` and parses them as a fragment inside a `context` element.
    ///
    /// The encoding is chosen as in [`parse_bytes`](Self::parse_bytes), and the document equals
    /// the one [`parse_fragment_with_config`](Self::parse_fragment_with_config) builds from the
    /// decoded text.
    ///
    /// # Errors
    ///
    /// Same as [`Soup::parse_with_config`].
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::{DecodeOptions, Soup, SoupConfig};
    ///
    /// let options = DecodeOptions::new().label("windows-1251");
    /// let (soup, report) =
    ///     Soup::parse_fragment_bytes(b"<td>\xcf</td>", &options, "tr", SoupConfig::default())?;
    ///
    /// assert_eq!(report.name, "windows-1251");
    /// assert_eq!(soup.text(), "\u{41f}");
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    #[cfg(feature = "encoding")]
    pub fn parse_fragment_bytes(
        bytes: &[u8],
        options: &DecodeOptions<'_>,
        context: &str,
        config: SoupConfig,
    ) -> ParseResult<(Self, EncodingReport)> {
        let (text, report) = encoding::decode(bytes, options);
        Ok((Self::parse_fragment_with_config(&text, context, config)?, report))
    }

    // ==================== Query Methods ====================

    /// Finds the first element matching the given CSS selector.
    ///
    /// # Errors
    ///
    /// Returns [`QueryError::InvalidSelector`](crate::QueryError::InvalidSelector) if the selector
    /// syntax is invalid.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<div><span class=\"item\">Hello</span></div>");
    /// let span = soup.find("span.item").unwrap().unwrap();
    /// assert_eq!(span.text(), "Hello");
    /// ```
    pub fn find(&self, selector: &str) -> QueryResult<Option<Tag<'_>>> {
        find(&self.document, selector).map(|opt| opt.map(|id| Tag::new(&self.document, id)))
    }

    /// Finds all elements matching the given CSS selector.
    ///
    /// # Errors
    ///
    /// Returns [`QueryError::InvalidSelector`](crate::QueryError::InvalidSelector) if the selector
    /// syntax is invalid.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<ul><li>A</li><li>B</li></ul>");
    /// let items = soup.find_all("li").unwrap();
    /// assert_eq!(items.len(), 2);
    /// ```
    pub fn find_all(&self, selector: &str) -> QueryResult<Vec<Tag<'_>>> {
        find_all(&self.document, selector)
            .map(|ids| ids.into_iter().map(|id| Tag::new(&self.document, id)).collect())
    }

    /// Selects elements using a CSS selector.
    ///
    /// This is an alias for [`Soup::find_all`] for users familiar with
    /// the CSS selector API.
    ///
    /// # Errors
    ///
    /// Returns [`QueryError::InvalidSelector`](crate::QueryError::InvalidSelector) if the selector
    /// syntax is invalid.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<div class=\"a\"><span class=\"b\">Text</span></div>");
    /// let results = soup.select("div.a > span.b").unwrap();
    /// assert_eq!(results.len(), 1);
    /// ```
    pub fn select(&self, selector: &str) -> QueryResult<Vec<Tag<'_>>> {
        self.find_all(selector)
    }

    /// Finds the first element using a pre-compiled selector.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::{Soup, query::CompiledSelector};
    ///
    /// let selector = CompiledSelector::compile("div.item").unwrap();
    /// let soup = Soup::parse("<div class=\"item\">Text</div>");
    /// let result = soup.find_compiled(&selector);
    /// assert!(result.is_some());
    /// ```
    #[must_use]
    pub fn find_compiled(&self, selector: &CompiledSelector) -> Option<Tag<'_>> {
        find_compiled(&self.document, selector).map(|id| Tag::new(&self.document, id))
    }

    /// Finds all elements using a pre-compiled selector.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::{Soup, query::CompiledSelector};
    ///
    /// let selector = CompiledSelector::compile("li").unwrap();
    /// let soup = Soup::parse("<ul><li>A</li><li>B</li></ul>");
    /// let items = soup.select_compiled(&selector);
    /// assert_eq!(items.len(), 2);
    /// ```
    #[must_use]
    pub fn select_compiled(&self, selector: &CompiledSelector) -> Vec<Tag<'_>> {
        find_all_compiled(&self.document, selector)
            .into_iter()
            .map(|id| Tag::new(&self.document, id))
            .collect()
    }

    /// Extracts text content from all elements matching a CSS selector.
    ///
    /// Returns the concatenated text content of each matching element.
    ///
    /// # Errors
    ///
    /// Returns [`QueryError::InvalidSelector`](crate::QueryError::InvalidSelector) if the selector
    /// syntax is invalid.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<ul><li>First</li><li>Second</li></ul>");
    /// let texts = soup.select_text("li").unwrap();
    /// assert_eq!(texts, vec!["First", "Second"]);
    /// ```
    pub fn select_text(&self, selector: &str) -> QueryResult<Vec<String>> {
        select_text(&self.document, selector)
    }

    /// Extracts attribute values from all elements matching a CSS selector.
    ///
    /// Returns `Some(value)` if the attribute exists, `None` if it doesn't.
    ///
    /// The attribute name is matched as [`Tag::get`](crate::Tag::get) matches it.
    ///
    /// # Errors
    ///
    /// Returns [`QueryError::InvalidSelector`](crate::QueryError::InvalidSelector) if the selector
    /// syntax is invalid.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<a href='/a'>A</a><a>B</a>");
    /// let hrefs = soup.select_attr("a", "href").unwrap();
    /// assert_eq!(hrefs, vec![Some("/a".to_string()), None]);
    /// ```
    pub fn select_attr(&self, selector: &str, attr: &str) -> QueryResult<Vec<Option<String>>> {
        select_attr(&self.document, selector, attr)
    }

    // ==================== Document Methods ====================

    /// Returns the root element of the document.
    ///
    /// This is typically the `<html>` element.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<html><body>text</body></html>");
    /// if let Some(root) = soup.root() {
    ///     assert_eq!(root.name(), Some("html"));
    /// }
    /// ```
    #[must_use]
    pub fn root(&self) -> Option<Tag<'_>> {
        self.document.root().map(|id| Tag::new(&self.document, id))
    }

    /// Returns the text of the first HTML `title` element in document order, if there is one.
    ///
    /// Like `document.title` in browsers, this ignores the `title` elements of inline SVG, which
    /// label icons.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<html><head><title>My Page</title></head></html>");
    /// assert_eq!(soup.title(), Some("My Page".to_string()));
    ///
    /// let soup = Soup::parse("<svg><title>icon</title></svg>");
    /// assert_eq!(soup.title(), None);
    /// ```
    #[must_use]
    pub fn title(&self) -> Option<String> {
        let root = self.document.root()?;
        let title = std::iter::once(root).chain(self.document.descendants(root)).find(|&id| {
            self.document.get(id).is_some_and(|node| {
                matches!(
                    node.kind(),
                    NodeKind::Element { name, namespace: Namespace::Html, .. } if name == "title"
                )
            })
        })?;
        Some(Tag::new(&self.document, title).text())
    }

    /// Returns the document's text content with tags stripped.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<div>Hello <b>World</b></div>");
    /// let text = soup.text();
    /// assert!(text.contains("Hello"));
    /// assert!(text.contains("World"));
    /// ```
    #[must_use]
    pub fn text(&self) -> String {
        let Some(root) = self.document.root() else {
            return String::new();
        };
        let mut result = String::new();
        collect_text(&self.document, root, &mut result);
        result
    }

    /// Returns the text of the document, joined as `options` say.
    ///
    /// With default options the result equals [`text`](Self::text). See [`TextOptions`] for
    /// what counts as one piece of text.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::{Soup, TextOptions};
    ///
    /// let soup = Soup::parse("<p>a</p><p>b</p>");
    ///
    /// assert_eq!(soup.text_with(&TextOptions::new().separator("\n")), "a\nb");
    /// ```
    #[must_use]
    pub fn text_with(&self, options: &TextOptions<'_>) -> String {
        self.root().map_or_default(|root| root.text_with(options))
    }

    /// Returns the document as an HTML string.
    ///
    /// A document from `parse_xml` is written as XML, which must not be inserted into an HTML
    /// page.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<div><span>text</span></div>");
    /// let html = soup.to_html();
    /// assert!(html.contains("<div>"));
    /// assert!(html.contains("<span>"));
    /// ```
    #[must_use]
    pub fn to_html(&self) -> String {
        self.root().map_or_default(|tag| tag.outer_html())
    }
}

/// Estimates the number of nodes from the number of `<`, so that the arena rarely grows while
/// parsing: growing keeps the old and the new buffer alive at once. The bound of one node per
/// 16 bytes keeps input made of `<` from reserving more than it could fill.
fn estimate_node_count(html: &str) -> usize {
    // A `u8` counter per chunk of at most 255 bytes cannot overflow and vectorizes far better
    // than counting in `usize`, which shows on documents that are mostly text.
    let tags: usize = html
        .as_bytes()
        .chunks(usize::from(u8::MAX))
        .map(|chunk| {
            usize::from(chunk.iter().fold(0_u8, |count, &byte| count + u8::from(byte == b'<')))
        })
        .sum();
    tags.min(html.len() / 16).max(256)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use super::*;

    #[test]
    fn test_soup_config_default() {
        let config = SoupConfig::default();
        assert_eq!(config.max_depth, 512);
        assert!(!config.strict_mode);
        assert!(!config.preserve_whitespace);
        assert!(!config.include_comments);
    }

    #[test]
    fn test_soup_config_builder() {
        let config = SoupConfig::builder()
            .max_depth(128)
            .strict_mode(true)
            .preserve_whitespace(true)
            .include_comments(true)
            .build();
        assert_eq!(config.max_depth, 128);
        assert!(config.strict_mode);
        assert!(config.preserve_whitespace);
        assert!(config.include_comments);
    }

    #[test]
    fn test_soup_parse_creates_document() {
        let soup = Soup::parse("<html><body>Hello</body></html>");
        assert!(soup.document().root().is_some());
    }

    #[test]
    fn test_soup_parse_empty_creates_empty_document() {
        let soup = Soup::parse("");
        assert!(soup.document().is_empty());
    }

    #[test]
    fn test_soup_parse_with_config() {
        let config = SoupConfig::builder().max_depth(256).build();
        let soup = Soup::parse_with_config("<div>Test</div>", config).unwrap();
        assert!(soup.document().root().is_some());
    }

    #[test]
    fn test_soup_find() {
        let soup = Soup::parse("<div><span class=\"item\">text</span></div>");
        let result = soup.find("span.item").unwrap();
        assert!(result.is_some());
        assert_eq!(result.unwrap().name(), Some("span"));
    }

    #[test]
    fn test_soup_find_returns_none() {
        let soup = Soup::parse("<div>text</div>");
        let result = soup.find("span").unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_soup_find_invalid_selector() {
        let soup = Soup::parse("<div>text</div>");
        let result = soup.find("[");
        assert!(result.is_err());
    }

    #[test]
    fn test_soup_find_all() {
        let soup = Soup::parse("<ul><li>A</li><li>B</li><li>C</li></ul>");
        let items = soup.find_all("li").unwrap();
        assert_eq!(items.len(), 3);
    }

    #[test]
    fn test_soup_select() {
        let soup = Soup::parse("<div class=\"a\"><span class=\"b\">text</span></div>");
        let results = soup.select("div.a > span.b").unwrap();
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_soup_root() {
        let soup = Soup::parse("<html><body>text</body></html>");
        let root = soup.root();
        assert!(root.is_some());
        assert_eq!(root.unwrap().name(), Some("html"));
    }

    #[test]
    fn test_soup_title() {
        let soup = Soup::parse("<html><head><title>Test Title</title></head></html>");
        assert_eq!(soup.title(), Some("Test Title".to_string()));
    }

    #[test]
    fn test_soup_title_missing() {
        let soup = Soup::parse("<html><body>no title</body></html>");
        assert_eq!(soup.title(), None);
    }

    #[test]
    fn test_soup_text() {
        let soup = Soup::parse("<div>Hello <b>World</b>!</div>");
        let text = soup.text();
        assert!(text.contains("Hello"));
        assert!(text.contains("World"));
        assert!(text.contains('!'));
    }

    #[test]
    fn test_soup_to_html() {
        let soup = Soup::parse("<div><span>text</span></div>");
        let html = soup.to_html();
        assert!(html.contains("<div>"));
        assert!(html.contains("<span>text</span>"));
        assert!(html.contains("</div>"));
    }

    #[test]
    fn test_soup_empty_to_html() {
        let soup = Soup::parse("");
        let html = soup.to_html();
        assert_eq!(html.len(), 0);
    }

    #[test]
    fn test_soup_find_by_class() {
        let soup = Soup::parse("<div class=\"foo bar\">text</div>");
        let result = soup.find(".foo").unwrap();
        assert!(result.is_some());
    }

    #[test]
    fn test_soup_find_by_id() {
        let soup = Soup::parse("<div id=\"main\">text</div>");
        let result = soup.find("#main").unwrap();
        assert!(result.is_some());
    }

    #[test]
    fn test_soup_find_compound_selector() {
        let soup =
            Soup::parse("<div class=\"foo\" id=\"bar\">text</div><div class=\"foo\">other</div>");
        let result = soup.find("div.foo#bar").unwrap();
        assert!(result.is_some());
    }

    #[test]
    fn test_soup_find_descendant() {
        let soup = Soup::parse("<div><ul><li>item</li></ul></div>");
        let result = soup.find("div li").unwrap();
        assert!(result.is_some());
        assert_eq!(result.unwrap().name(), Some("li"));
    }

    #[test]
    fn test_soup_find_child_combinator() {
        let soup =
            Soup::parse("<div><span>direct</span></div><div><ul><span>nested</span></ul></div>");
        let results = soup.select("div > span").unwrap();
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_soup_find_with_attribute() {
        let soup = Soup::parse("<input type=\"text\"><input type=\"password\">");
        let result = soup.find("input[type=\"text\"]").unwrap();
        assert!(result.is_some());
    }

    #[test]
    fn test_soup_find_compiled() {
        use crate::query::CompiledSelector;

        let selector = CompiledSelector::compile("div.item").unwrap();
        let soup = Soup::parse("<div class=\"item\">Text</div>");
        let result = soup.find_compiled(&selector);
        assert!(result.is_some());
        assert_eq!(result.unwrap().text(), "Text");
    }

    #[test]
    fn test_soup_select_compiled() {
        use crate::query::CompiledSelector;

        let selector = CompiledSelector::compile("li").unwrap();
        let soup = Soup::parse("<ul><li>A</li><li>B</li></ul>");
        let items = soup.select_compiled(&selector);
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn test_compiled_selector_reuse() {
        use crate::query::CompiledSelector;

        let selector = CompiledSelector::compile("li").unwrap();

        let soup1 = Soup::parse("<ul><li>A</li></ul>");
        let soup2 = Soup::parse("<ul><li>X</li><li>Y</li></ul>");

        assert_eq!(soup1.select_compiled(&selector).len(), 1);
        assert_eq!(soup2.select_compiled(&selector).len(), 2);
    }

    #[test]
    fn test_estimate_node_count_follows_the_tags() {
        assert_eq!(estimate_node_count(""), 256);
        assert_eq!(estimate_node_count(&"<p>a paragraph of text</p>".repeat(1000)), 1625);
        assert_eq!(estimate_node_count(&"<p>a paragraph with more text</p>".repeat(1000)), 2000);
        assert_eq!(estimate_node_count(&"<".repeat(1_000_000)), 62_500);
        assert_eq!(estimate_node_count(&"x".repeat(1_000_000)), 256);
        assert_eq!(estimate_node_count(&"<i>a paragraph of</i>".repeat(100_000)), 131_250);
    }

    #[test]
    fn test_many_repeated_body_tags_merge_every_attribute() {
        let mut html = String::new();
        for i in 0..40_000 {
            write!(html, "<body a{i}>").unwrap();
        }
        let soup = Soup::parse(&html);
        let body = soup.find("body").unwrap().unwrap();

        assert!(body.has_attr("a0") && body.has_attr("a39999"));
        assert_eq!(body.outer_html().matches("=\"\"").count(), 40_000);
    }
}
