//! Tag element wrapper for WASM.

use std::rc::Rc;

use js_sys::{Array, Object};
use scrape_core::{Document, NodeId, Soup as CoreSoup, Tag as CoreTag};
use wasm_bindgen::prelude::*;

use crate::{
    error::{js_error, string_arg},
    options::extract_text,
    selector::CompiledSelector,
};

/// An HTML element in the DOM tree.
///
/// Provides access to element content, attributes, and tree navigation.
///
/// @example
/// ```javascript
/// const soup = new Soup('<div class="test">Hello</div>');
/// const div = soup.find("div");
/// console.log(div.name);          // "div"
/// console.log(div.text);          // "Hello"
/// console.log(div.attr("class")); // "test"
/// ```
#[wasm_bindgen]
pub struct Tag {
    soup: Rc<CoreSoup>,
    id: NodeId,
}

impl Tag {
    /// Creates a new Tag from soup reference and node ID.
    #[must_use]
    pub fn new(soup: Rc<CoreSoup>, id: NodeId) -> Self {
        Self { soup, id }
    }

    /// Gets a reference to the document.
    fn doc(&self) -> &Document {
        self.soup.document()
    }

    fn as_core(&self) -> CoreTag<'_> {
        CoreTag::new(self.doc(), self.id)
    }

    fn wrap(&self, tag: CoreTag<'_>) -> Self {
        Self::new(Rc::clone(&self.soup), tag.node_id())
    }

    fn wrap_all<'a>(&self, tags: impl IntoIterator<Item = CoreTag<'a>>) -> Vec<Self> {
        tags.into_iter().map(|tag| self.wrap(tag)).collect()
    }
}

#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
impl Tag {
    // ==================== Content Properties ====================

    /// Get the tag name (e.g., "div", "span").
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> Option<String> {
        self.as_core().name().map(String::from)
    }

    /// Get the text content of this element and all descendants.
    #[wasm_bindgen(getter)]
    pub fn text(&self) -> String {
        self.as_core().text()
    }

    /// Get the text of this element with a separator and per-piece stripping.
    ///
    /// @param options - `separator` and `strip`; without them the result equals `text`
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` if the options are rejected.
    #[wasm_bindgen(js_name = "getText")]
    pub fn get_text(
        &self,
        #[wasm_bindgen(unchecked_optional_param_type = "TextOptions")] options: JsValue,
    ) -> Result<String, JsValue> {
        extract_text(options, |options| self.as_core().text_with(options))
    }

    /// Get the inner HTML content (excluding this element's tags).
    #[wasm_bindgen(getter, js_name = "innerHTML")]
    pub fn inner_html(&self) -> String {
        self.as_core().inner_html()
    }

    /// Get the outer HTML (including this element's tags).
    #[wasm_bindgen(getter, js_name = "outerHTML")]
    pub fn outer_html(&self) -> String {
        self.as_core().outer_html()
    }

    // ==================== Attribute Methods ====================

    /// Get an attribute value by name.
    ///
    /// @param name - The attribute name
    /// @returns The attribute value, or undefined if not present
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` if the name is not a string.
    pub fn get(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
    ) -> Result<Option<String>, JsValue> {
        let name = string_arg(&name, "name")?;
        Ok(self.as_core().get(&name).map(String::from))
    }

    /// Get an attribute value by name (alias for get).
    ///
    /// @param name - The attribute name
    /// @returns The attribute value, or undefined if not present
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` if the name is not a string.
    pub fn attr(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
    ) -> Result<Option<String>, JsValue> {
        self.get(name)
    }

    /// Check if the element has an attribute.
    ///
    /// @param name - The attribute name
    /// @returns True if the attribute exists
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` if the name is not a string.
    #[wasm_bindgen(js_name = "hasAttr")]
    pub fn has_attr(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
    ) -> Result<bool, JsValue> {
        let name = string_arg(&name, "name")?;
        Ok(self.as_core().has_attr(&name))
    }

    /// Get all attributes as an object.
    ///
    /// # Errors
    ///
    /// Returns an error if the JavaScript engine cannot create the object.
    #[wasm_bindgen(getter)]
    pub fn attrs(&self) -> Result<Object, JsValue> {
        let entries: Array = self
            .as_core()
            .attrs()
            .into_iter()
            .flatten()
            .map(|(name, value)| Array::of2(&name.into(), &value.into()))
            .collect();
        // `fromEntries` defines own properties, so `__proto__` does not set the prototype.
        Object::from_entries(&entries)
    }

    /// Check if the element has a specific class.
    ///
    /// @param className - The class name to check
    /// @returns True if the element has the class
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` if the class name is not a string.
    #[wasm_bindgen(js_name = "hasClass")]
    pub fn has_class(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] class_name: JsValue,
    ) -> Result<bool, JsValue> {
        let class_name = string_arg(&class_name, "className")?;
        Ok(self.as_core().has_class(&class_name))
    }

    /// Get all classes as an array.
    #[wasm_bindgen(getter)]
    pub fn classes(&self) -> Vec<String> {
        self.as_core().classes().map(String::from).collect()
    }

    // ==================== Navigation Properties ====================

    /// Get the parent element.
    #[wasm_bindgen(getter)]
    pub fn parent(&self) -> Option<Self> {
        self.as_core().parent().map(|tag| self.wrap(tag))
    }

    /// Get all direct child elements.
    #[wasm_bindgen(getter)]
    pub fn children(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().children())
    }

    /// Get the next sibling element.
    #[wasm_bindgen(getter, js_name = "nextSibling")]
    pub fn next_sibling(&self) -> Option<Self> {
        self.as_core().next_sibling().map(|tag| self.wrap(tag))
    }

    /// Get the previous sibling element.
    #[wasm_bindgen(getter, js_name = "prevSibling")]
    pub fn prev_sibling(&self) -> Option<Self> {
        self.as_core().prev_sibling().map(|tag| self.wrap(tag))
    }

    /// Get all descendant elements.
    #[wasm_bindgen(getter)]
    pub fn descendants(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().descendants())
    }

    /// Get all ancestor elements (from parent toward root).
    #[wasm_bindgen(getter)]
    pub fn parents(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().parents())
    }

    /// Get all ancestor elements (alias for parents).
    #[wasm_bindgen(getter)]
    pub fn ancestors(&self) -> Vec<Self> {
        self.parents()
    }

    /// Find the nearest ancestor matching a CSS selector.
    ///
    /// @param selector - CSS selector string
    /// @returns The nearest matching ancestor Tag, or undefined if not found
    /// @throws Error if the selector syntax is invalid
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid or not a string.
    pub fn closest(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
    ) -> Result<Option<Self>, JsValue> {
        let selector = string_arg(&selector, "selector")?;
        self.as_core()
            .closest(&selector)
            .map_err(js_error)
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
    /// Returns an error if the selector is invalid or not a string.
    pub fn matches(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
    ) -> Result<bool, JsValue> {
        let selector = string_arg(&selector, "selector")?;
        self.as_core().matches(&selector).map_err(js_error)
    }

    /// Check whether this element matches a compiled selector.
    ///
    /// @param selector - A compiled CSS selector
    /// @returns True if the element matches
    #[wasm_bindgen(js_name = "matchesCompiled")]
    pub fn matches_compiled(&self, selector: &CompiledSelector) -> bool {
        self.as_core().matches_compiled(&selector.inner)
    }

    /// Get all following sibling elements.
    #[wasm_bindgen(getter, js_name = "nextSiblings")]
    pub fn next_siblings(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().next_siblings())
    }

    /// Get all preceding sibling elements (in reverse order).
    #[wasm_bindgen(getter, js_name = "prevSiblings")]
    pub fn prev_siblings(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().prev_siblings())
    }

    /// Get all sibling elements (excluding self, in document order).
    #[wasm_bindgen(getter)]
    pub fn siblings(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().siblings())
    }

    // ==================== Scoped Query Methods ====================

    /// Find the first descendant matching a CSS selector.
    ///
    /// @param selector - CSS selector string
    /// @returns The first matching Tag, or undefined if not found
    /// @throws Error if the selector syntax is invalid
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid or not a string.
    pub fn find(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
    ) -> Result<Option<Self>, JsValue> {
        let selector = string_arg(&selector, "selector")?;
        self.as_core()
            .find(&selector)
            .map_err(js_error)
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
    /// Returns an error if the selector is invalid or not a string.
    #[wasm_bindgen(js_name = "findAll")]
    pub fn find_all(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
    ) -> Result<Vec<Self>, JsValue> {
        let selector = string_arg(&selector, "selector")?;
        self.as_core().find_all(&selector).map_err(js_error).map(|tags| self.wrap_all(tags))
    }

    /// Find all descendants matching a CSS selector (alias for findAll).
    ///
    /// @param selector - CSS selector string
    /// @returns Array of matching Tag instances
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid or not a string.
    pub fn select(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
    ) -> Result<Vec<Self>, JsValue> {
        self.find_all(selector)
    }

    /// Get the number of direct child elements.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> u32 {
        u32::try_from(self.as_core().children().count()).unwrap_or(u32::MAX)
    }

    // ==================== Compiled Selector Methods ====================

    /// Find the first descendant matching a compiled selector.
    ///
    /// @param selector - A compiled CSS selector
    /// @returns The first matching Tag, or undefined if not found
    #[wasm_bindgen(js_name = "findCompiled")]
    pub fn find_compiled(&self, selector: &CompiledSelector) -> Option<Self> {
        self.as_core().find_compiled(&selector.inner).map(|tag| self.wrap(tag))
    }

    /// Find all descendants matching a compiled selector.
    ///
    /// @param selector - A compiled CSS selector
    /// @returns Array of matching Tag instances
    #[wasm_bindgen(js_name = "selectCompiled")]
    pub fn select_compiled(&self, selector: &CompiledSelector) -> Vec<Self> {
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
    #[wasm_bindgen(getter, js_name = "textNodes")]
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
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` if the name is not a string.
    #[wasm_bindgen(js_name = "childrenByName")]
    pub fn children_by_name(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
    ) -> Result<Vec<Self>, JsValue> {
        let name = string_arg(&name, "name")?;
        Ok(self.wrap_all(self.as_core().children_by_name(&name)))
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
    ///
    /// # Errors
    ///
    /// Returns a `TypeError` if the class name is not a string.
    #[wasm_bindgen(js_name = "childrenByClass")]
    pub fn children_by_class(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] class_name: JsValue,
    ) -> Result<Vec<Self>, JsValue> {
        let class_name = string_arg(&class_name, "className")?;
        Ok(self.wrap_all(self.as_core().children_by_class(&class_name)))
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
    /// Returns an error if the selector is invalid or not a string.
    #[wasm_bindgen(js_name = "selectText")]
    pub fn select_text(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
    ) -> Result<Vec<String>, JsValue> {
        let selector = string_arg(&selector, "selector")?;
        self.as_core().select_text(&selector).map_err(js_error)
    }

    /// Extract attribute values from all descendants matching a selector.
    ///
    /// @param selector - CSS selector string
    /// @param attr - Attribute name to extract
    /// @returns Array of attribute values (undefined if attribute is missing)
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
    /// Returns an error if the selector is invalid or not a string.
    #[wasm_bindgen(js_name = "selectAttr")]
    pub fn select_attr(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
        #[wasm_bindgen(unchecked_param_type = "string")] attr: JsValue,
    ) -> Result<Vec<JsValue>, JsValue> {
        let selector = string_arg(&selector, "selector")?;
        let attr = string_arg(&attr, "attr")?;
        self.as_core().select_attr(&selector, &attr).map_err(js_error).map(|values| {
            values.into_iter().map(|opt| opt.map_or(JsValue::UNDEFINED, JsValue::from)).collect()
        })
    }

    /// Check whether another `Tag` refers to the same element of the same document.
    ///
    /// Every lookup returns a new JavaScript object, so `===` cannot answer this.
    ///
    /// @param other - The tag to compare with
    /// @returns True for the same element of the same parsed document
    pub fn equals(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.soup, &other.soup) && self.id == other.id
    }
}

impl Clone for Tag {
    fn clone(&self) -> Self {
        Self { soup: Rc::clone(&self.soup), id: self.id }
    }
}
