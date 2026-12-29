//! Node.js wrapper for Tag element.

#![expect(clippy::needless_pass_by_value, reason = "napi extracts arguments by value")]
#![expect(clippy::use_self, reason = "napi typegen needs the type name in signatures")]

use std::sync::Arc;

use napi::bindgen_prelude::*;
use napi_derive::napi;
use scrape_core::{Document, NodeId, Soup as CoreSoup, Tag as CoreTag};

use crate::{error::IntoNapiError, selector::CompiledSelector, text::extract_text};

/// An HTML element in the document.
///
/// Provides access to element content, attributes, and tree navigation.
///
/// @example
/// ```javascript
/// const soup = new Soup('<div class="test">Hello</div>');
/// const div = soup.find("div");
/// console.log(div.name);         // "div"
/// console.log(div.text);         // "Hello"
/// console.log(div.attr("class")); // "test"
/// ```
#[napi]
pub struct Tag {
    soup: Arc<CoreSoup>,
    id: NodeId,
}

impl Tag {
    /// Create a new Tag from soup reference and node ID.
    pub fn new(soup: Arc<CoreSoup>, id: NodeId) -> Self {
        Self { soup, id }
    }

    /// Get the document reference.
    fn doc(&self) -> &Document {
        self.soup.document()
    }

    fn as_core(&self) -> CoreTag<'_> {
        CoreTag::new(self.doc(), self.id)
    }

    fn wrap(&self, tag: CoreTag<'_>) -> Self {
        Self::new(Arc::clone(&self.soup), tag.node_id())
    }

    fn wrap_all<'a>(&self, tags: impl IntoIterator<Item = CoreTag<'a>>) -> Vec<Self> {
        tags.into_iter().map(|tag| self.wrap(tag)).collect()
    }
}

#[napi]
impl Tag {
    // ==================== Content Properties ====================

    /// Get the tag name (e.g., "div", "span").
    #[napi(getter)]
    pub fn name(&self) -> Option<String> {
        self.as_core().name().map(String::from)
    }

    /// Get the text content of this element and all descendants.
    #[napi(getter)]
    pub fn text(&self) -> String {
        self.as_core().text()
    }

    /// Get the text of this element with a separator and per-piece stripping.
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
        extract_text(options, |options| self.as_core().text_with(options))
    }

    /// Get the inner HTML content (excluding this element's tags).
    #[napi(getter, js_name = "innerHTML")]
    pub fn inner_html(&self) -> String {
        self.as_core().inner_html()
    }

    /// Get the outer HTML (including this element's tags).
    #[napi(getter, js_name = "outerHTML")]
    pub fn outer_html(&self) -> String {
        self.as_core().outer_html()
    }

    // ==================== Attribute Methods ====================

    /// Get an attribute value by name.
    ///
    /// @param name - The attribute name
    /// @returns The attribute value, or null if not present
    #[napi(js_name = "attr")]
    pub fn get_attr(&self, name: String) -> Option<String> {
        self.as_core().get(&name).map(String::from)
    }

    /// Get an attribute value by name (alias for attr).
    ///
    /// @param name - The attribute name
    /// @returns The attribute value, or null if not present
    #[napi]
    pub fn get(&self, name: String) -> Option<String> {
        self.get_attr(name)
    }

    /// Check if the element has an attribute.
    ///
    /// @param name - The attribute name
    /// @returns True if the attribute exists
    #[napi(js_name = "hasAttr")]
    pub fn has_attr(&self, name: String) -> bool {
        self.as_core().has_attr(&name)
    }

    /// Get all attributes as an object.
    ///
    /// # Errors
    ///
    /// Returns an error if the JavaScript engine cannot create or fill the object.
    #[napi(getter, ts_return_type = "Record<string, string>")]
    pub fn attrs<'env>(&self, env: &'env Env) -> Result<Object<'env>> {
        let mut object = Object::new(env)?;
        for (name, value) in self.as_core().attrs().into_iter().flatten() {
            // Assigning `__proto__` would set the prototype instead of creating a key.
            if name == "__proto__" {
                let property = Property::new().with_utf8_name(name)?.with_napi_value(env, value)?;
                object.define_properties(&[property])?;
            } else {
                object.set(name, value)?;
            }
        }
        Ok(object)
    }

    /// Check if the element has a specific class.
    ///
    /// @param className - The class name to check
    /// @returns True if the element has the class
    #[napi(js_name = "hasClass")]
    pub fn has_class(&self, class_name: String) -> bool {
        self.as_core().has_class(&class_name)
    }

    /// Get all classes as an array.
    #[napi(getter)]
    pub fn classes(&self) -> Vec<String> {
        self.as_core().classes().map(String::from).collect()
    }

    // ==================== Navigation Properties ====================

    /// Get the parent element.
    #[napi(getter)]
    pub fn parent(&self) -> Option<Tag> {
        self.as_core().parent().map(|tag| self.wrap(tag))
    }

    /// Get all direct child elements.
    #[napi(getter)]
    pub fn children(&self) -> Vec<Tag> {
        self.wrap_all(self.as_core().children())
    }

    /// Get the next sibling element.
    #[napi(getter, js_name = "nextSibling")]
    pub fn next_sibling(&self) -> Option<Tag> {
        self.as_core().next_sibling().map(|tag| self.wrap(tag))
    }

    /// Get the previous sibling element.
    #[napi(getter, js_name = "prevSibling")]
    pub fn prev_sibling(&self) -> Option<Tag> {
        self.as_core().prev_sibling().map(|tag| self.wrap(tag))
    }

    /// Get all descendant elements.
    #[napi(getter)]
    pub fn descendants(&self) -> Vec<Tag> {
        self.wrap_all(self.as_core().descendants())
    }

    /// Get all ancestor elements (from parent toward root).
    #[napi(getter)]
    pub fn parents(&self) -> Vec<Tag> {
        self.wrap_all(self.as_core().parents())
    }

    /// Get all ancestor elements (alias for parents).
    #[napi(getter)]
    pub fn ancestors(&self) -> Vec<Tag> {
        self.parents()
    }

    /// Find the nearest ancestor matching a CSS selector.
    ///
    /// @param selector - CSS selector string
    /// @returns The nearest matching ancestor Tag, or null if not found
    /// @throws Error if the selector syntax is invalid
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    #[napi]
    pub fn closest(&self, selector: String) -> Result<Option<Tag>> {
        self.as_core()
            .closest(&selector)
            .map_err(IntoNapiError::into_napi_error)
            .map(|found| found.map(|tag| self.wrap(tag)))
    }

    /// Check whether this element matches a CSS selector.
    ///
    /// The selector is matched against the whole document; `:scope` is this element.
    ///
    /// @param selector - CSS selector string
    /// @returns True if the element matches
    /// @throws Error if the selector syntax is invalid
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    #[napi]
    pub fn matches(&self, selector: String) -> Result<bool> {
        self.as_core().matches(&selector).map_err(IntoNapiError::into_napi_error)
    }

    /// Check whether this element matches a compiled selector.
    ///
    /// @param selector - A compiled CSS selector
    /// @returns True if the element matches
    #[napi(js_name = "matchesCompiled")]
    pub fn matches_compiled(&self, selector: &CompiledSelector) -> bool {
        self.as_core().matches_compiled(&selector.inner)
    }

    /// Get all following sibling elements.
    #[napi(getter, js_name = "nextSiblings")]
    pub fn next_siblings(&self) -> Vec<Tag> {
        self.wrap_all(self.as_core().next_siblings())
    }

    /// Get all preceding sibling elements (in reverse order).
    #[napi(getter, js_name = "prevSiblings")]
    pub fn prev_siblings(&self) -> Vec<Tag> {
        self.wrap_all(self.as_core().prev_siblings())
    }

    /// Get all sibling elements (excluding self, in document order).
    #[napi(getter)]
    pub fn siblings(&self) -> Vec<Tag> {
        self.wrap_all(self.as_core().siblings())
    }

    // ==================== Scoped Query Methods ====================

    /// Find the first descendant matching a CSS selector.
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
        self.as_core()
            .find(&selector)
            .map_err(IntoNapiError::into_napi_error)
            .map(|found| found.map(|tag| self.wrap(tag)))
    }

    /// Find all descendants matching a CSS selector.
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
        self.as_core()
            .find_all(&selector)
            .map_err(IntoNapiError::into_napi_error)
            .map(|tags| self.wrap_all(tags))
    }

    /// Find all descendants matching a CSS selector (alias for findAll).
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    #[napi]
    pub fn select(&self, selector: String) -> Result<Vec<Tag>> {
        self.find_all(selector)
    }

    /// Get the number of direct child elements.
    #[napi(getter)]
    pub fn length(&self) -> u32 {
        u32::try_from(self.as_core().children().count()).unwrap_or(u32::MAX)
    }

    // ==================== Compiled Selector Methods ====================

    /// Find the first descendant matching a compiled selector.
    ///
    /// @param selector - A compiled CSS selector
    /// @returns The first matching Tag, or null if not found
    #[napi(js_name = "findCompiled")]
    pub fn find_compiled(&self, selector: &CompiledSelector) -> Option<Tag> {
        self.as_core().find_compiled(&selector.inner).map(|tag| self.wrap(tag))
    }

    /// Find all descendants matching a compiled selector.
    ///
    /// @param selector - A compiled CSS selector
    /// @returns Array of matching Tag instances
    #[napi(js_name = "selectCompiled")]
    pub fn select_compiled(&self, selector: &CompiledSelector) -> Vec<Tag> {
        self.wrap_all(self.as_core().select_compiled(&selector.inner))
    }

    // ==================== Text and Iterator Methods ====================

    /// Get all direct text nodes (excluding descendants).
    ///
    /// @returns Array of text content strings
    ///
    /// @example
    /// ```javascript
    /// const soup = new Soup("<div>Text1<span>Inner</span>Text2</div>");
    /// const div = soup.find("div");
    /// const texts = div.textNodes;
    /// // texts: ["Text1", "Text2"]
    /// ```
    #[napi(getter, js_name = "textNodes")]
    pub fn text_nodes(&self) -> Vec<String> {
        self.as_core().text_nodes().map(String::from).collect()
    }

    /// Get all direct child elements with a specific tag name.
    ///
    /// @param name - The tag name to filter by
    /// @returns Array of matching child Tag instances
    ///
    /// @example
    /// ```javascript
    /// const soup = new Soup("<div><p>A</p><span>B</span><p>C</p></div>");
    /// const div = soup.find("div");
    /// const paras = div.childrenByName("p");
    /// // paras.length: 2
    /// ```
    #[napi(js_name = "childrenByName")]
    pub fn children_by_name(&self, name: String) -> Vec<Tag> {
        self.wrap_all(self.as_core().children_by_name(&name))
    }

    /// Get all direct child elements with a specific class.
    ///
    /// @param className - The class name to filter by
    /// @returns Array of matching child Tag instances
    ///
    /// @example
    /// ```javascript
    /// const soup = new Soup("<div><p class='item'>A</p><span>B</span><p class='item'>C</p></div>");
    /// const div = soup.find("div");
    /// const items = div.childrenByClass("item");
    /// // items.length: 2
    /// ```
    #[napi(js_name = "childrenByClass")]
    pub fn children_by_class(&self, class_name: String) -> Vec<Tag> {
        self.wrap_all(self.as_core().children_by_class(&class_name))
    }

    // ==================== Extraction Methods ====================

    /// Extract text content from all descendants matching a selector.
    ///
    /// @param selector - CSS selector string
    /// @returns Array of text content strings
    /// @throws Error if the selector syntax is invalid
    ///
    /// @example
    /// ```javascript
    /// const soup = new Soup("<div><p>A</p><p>B</p></div>");
    /// const div = soup.find("div");
    /// const texts = div.selectText("p");
    /// // texts: ["A", "B"]
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    #[napi(js_name = "selectText")]
    pub fn select_text(&self, selector: String) -> Result<Vec<String>> {
        self.as_core().select_text(&selector).map_err(IntoNapiError::into_napi_error)
    }

    /// Extract attribute values from all descendants matching a selector.
    ///
    /// @param selector - CSS selector string
    /// @param attr - Attribute name to extract
    /// @returns Array of attribute values (null if attribute is missing)
    /// @throws Error if the selector syntax is invalid
    ///
    /// @example
    /// ```javascript
    /// const soup = new Soup("<div><a href='/a'>A</a><a href='/b'>B</a></div>");
    /// const div = soup.find("div");
    /// const hrefs = div.selectAttr("a", "href");
    /// // hrefs: ["/a", "/b"]
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    #[napi(js_name = "selectAttr")]
    pub fn select_attr(&self, selector: String, attr: String) -> Result<Vec<Option<String>>> {
        self.as_core().select_attr(&selector, &attr).map_err(IntoNapiError::into_napi_error)
    }

    // ==================== Identity ====================

    /// Check whether another `Tag` refers to the same element of the same document.
    ///
    /// Every lookup returns a new JavaScript object, so `===` cannot answer this.
    ///
    /// @param other - The tag to compare with
    /// @returns True for the same element of the same parsed document
    #[napi]
    pub fn equals(&self, other: &Tag) -> bool {
        Arc::ptr_eq(&self.soup, &other.soup) && self.id == other.id
    }
}

impl Clone for Tag {
    fn clone(&self) -> Self {
        Self { soup: Arc::clone(&self.soup), id: self.id }
    }
}
