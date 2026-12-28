//! Python wrapper for Tag element.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use pyo3::{
    exceptions::PyKeyError,
    prelude::*,
    types::{PyDict, PyString},
};
use scrape_core::{Document, NodeId, Soup, Tag as CoreTag, TextOptions};

use crate::{error::IntoPyErr, selector::PyCompiledSelector};

/// An HTML element in the document.
///
/// Provides access to element content, attributes, and tree navigation.
///
/// Example:
///     >>> soup = Soup("<div class='test'>Hello</div>")
///     >>> div = soup.find("div")
///     >>> print(div.name)
///     div
///     >>> print(div.get("class"))
///     test
#[pyclass(name = "Tag", frozen)]
pub struct PyTag {
    soup: Arc<Soup>,
    id: NodeId,
}

impl PyTag {
    /// Create a new PyTag from soup reference and node ID.
    pub fn new(soup: Arc<Soup>, id: NodeId) -> Self {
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

#[pymethods]
impl PyTag {
    // ==================== Content Properties ====================

    /// Get the tag name (e.g., "div", "span").
    #[getter]
    fn name(&self) -> Option<String> {
        self.as_core().name().map(String::from)
    }

    /// Get the text content of this element and all descendants.
    // PyO3 would generate the same wrapper for a getter named `text` and `get_text`.
    #[getter(text)]
    fn text_content(&self) -> String {
        self.as_core().text()
    }

    /// Get the text of this element with a separator and per-piece stripping.
    ///
    /// Args:
    ///     separator: Text put between two pieces.
    ///     strip: Trim each piece and skip the empty ones.
    ///
    /// Returns:
    ///     The joined text; with the defaults it equals `text`.
    #[pyo3(signature = (separator="", strip=false))]
    fn get_text(&self, separator: &str, strip: bool) -> String {
        self.as_core().text_with(&TextOptions::new().separator(separator).strip(strip))
    }

    /// Get the inner HTML content (excluding this element's tags).
    #[getter]
    fn inner_html(&self) -> String {
        self.as_core().inner_html()
    }

    /// Get the outer HTML (including this element's tags).
    #[getter]
    fn outer_html(&self) -> String {
        self.as_core().outer_html()
    }

    // ==================== Attribute Methods ====================

    /// Get an attribute value by name.
    ///
    /// Args:
    ///     name: The attribute name.
    ///     default: Returned unchanged if the attribute is not present.
    ///
    /// Returns:
    ///     The attribute value, or `default` if not present.
    #[pyo3(signature = (name, default=None))]
    fn get<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        default: Option<Bound<'py, PyAny>>,
    ) -> Option<Bound<'py, PyAny>> {
        self.as_core().get(name).map_or(default, |value| Some(PyString::new(py, value).into_any()))
    }

    /// Check if the element has an attribute.
    ///
    /// Args:
    ///     name: The attribute name.
    ///
    /// Returns:
    ///     True if the attribute exists.
    fn has_attr(&self, name: &str) -> bool {
        self.as_core().has_attr(name)
    }

    /// Get all attributes as a dictionary.
    #[getter]
    fn attrs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let dict = PyDict::new(py);
        if let Some(node) = self.doc().get(self.id)
            && let Some(attrs) = node.kind().attributes()
        {
            for (k, v) in attrs {
                dict.set_item(k, v)?;
            }
        }
        Ok(dict)
    }

    /// Check if the element has a specific class.
    ///
    /// Args:
    ///     class_name: The class name to check.
    ///
    /// Returns:
    ///     True if the element has the class.
    fn has_class(&self, class_name: &str) -> bool {
        self.as_core().has_class(class_name)
    }

    /// Get all classes as a list.
    #[getter]
    fn classes(&self) -> Vec<String> {
        self.as_core().classes().map(String::from).collect()
    }

    // ==================== Navigation Properties ====================

    /// Get the parent element.
    #[getter]
    fn parent(&self) -> Option<Self> {
        self.as_core().parent().map(|tag| self.wrap(tag))
    }

    /// Get all child elements.
    #[getter]
    fn children(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().children())
    }

    /// Get the next sibling element.
    #[getter]
    fn next_sibling(&self) -> Option<Self> {
        self.as_core().next_sibling().map(|tag| self.wrap(tag))
    }

    /// Get the previous sibling element.
    #[getter]
    fn prev_sibling(&self) -> Option<Self> {
        self.as_core().prev_sibling().map(|tag| self.wrap(tag))
    }

    /// Get all descendant elements.
    #[getter]
    fn descendants(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().descendants())
    }

    /// Get all ancestor elements (from parent toward root).
    #[getter]
    fn parents(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().parents())
    }

    /// Get all ancestor elements (alias for parents).
    #[getter]
    fn ancestors(&self) -> Vec<Self> {
        self.parents()
    }

    /// Find the nearest ancestor matching a CSS selector.
    ///
    /// Args:
    ///     selector: CSS selector string.
    ///
    /// Returns:
    ///     The nearest matching ancestor Tag, or None if not found.
    ///
    /// Raises:
    ///     ValueError: If the selector syntax is invalid.
    fn closest(&self, selector: &str) -> PyResult<Option<Self>> {
        self.as_core()
            .closest(selector)
            .map_err(IntoPyErr::into_py_err)
            .map(|found| found.map(|tag| self.wrap(tag)))
    }

    /// Check whether this element matches a CSS selector.
    ///
    /// The selector is matched against the whole document; `:scope` is this element.
    ///
    /// Args:
    ///     selector: CSS selector string.
    ///
    /// Returns:
    ///     True if the element matches.
    ///
    /// Raises:
    ///     ValueError: If the selector syntax is invalid.
    fn matches(&self, selector: &str) -> PyResult<bool> {
        self.as_core().matches(selector).map_err(IntoPyErr::into_py_err)
    }

    /// Check whether this element matches a pre-compiled selector.
    ///
    /// Args:
    ///     selector: A CompiledSelector instance.
    ///
    /// Returns:
    ///     True if the element matches.
    fn matches_compiled(&self, selector: &PyCompiledSelector) -> bool {
        self.as_core().matches_compiled(&selector.inner)
    }

    /// Get all following sibling elements.
    #[getter]
    fn next_siblings(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().next_siblings())
    }

    /// Get all preceding sibling elements (in reverse order).
    #[getter]
    fn prev_siblings(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().prev_siblings())
    }

    /// Get all sibling elements (excluding self, in document order).
    #[getter]
    fn siblings(&self) -> Vec<Self> {
        self.wrap_all(self.as_core().siblings())
    }

    // ==================== Scoped Query Methods ====================

    /// Find the first descendant matching a CSS selector.
    ///
    /// Args:
    ///     selector: CSS selector string.
    ///
    /// Returns:
    ///     The first matching Tag, or None if not found.
    ///
    /// Raises:
    ///     ValueError: If the selector syntax is invalid.
    fn find(&self, selector: &str) -> PyResult<Option<Self>> {
        self.as_core()
            .find(selector)
            .map_err(IntoPyErr::into_py_err)
            .map(|found| found.map(|tag| self.wrap(tag)))
    }

    /// Find all descendants matching a CSS selector.
    ///
    /// Args:
    ///     selector: CSS selector string.
    ///
    /// Returns:
    ///     List of matching Tag instances.
    ///
    /// Raises:
    ///     ValueError: If the selector syntax is invalid.
    fn find_all(&self, selector: &str) -> PyResult<Vec<Self>> {
        self.as_core()
            .find_all(selector)
            .map_err(IntoPyErr::into_py_err)
            .map(|tags| self.wrap_all(tags))
    }

    /// Find all descendants matching a CSS selector (alias for find_all).
    fn select(&self, selector: &str) -> PyResult<Vec<Self>> {
        self.find_all(selector)
    }

    /// Find the first descendant using a pre-compiled selector.
    ///
    /// Args:
    ///     selector: A CompiledSelector instance.
    ///
    /// Returns:
    ///     The first matching Tag, or None if not found.
    fn find_compiled(&self, selector: &PyCompiledSelector) -> Option<Self> {
        self.as_core().find_compiled(&selector.inner).map(|tag| self.wrap(tag))
    }

    /// Find all descendants using a pre-compiled selector.
    ///
    /// Args:
    ///     selector: A CompiledSelector instance.
    ///
    /// Returns:
    ///     List of matching Tag instances.
    fn select_compiled(&self, selector: &PyCompiledSelector) -> Vec<Self> {
        self.wrap_all(self.as_core().select_compiled(&selector.inner))
    }

    /// Get all text nodes in this element's subtree.
    ///
    /// Returns:
    ///     List of text content strings.
    fn text_nodes(&self) -> Vec<String> {
        self.as_core().text_nodes().map(String::from).collect()
    }

    /// Get child elements filtered by tag name.
    ///
    /// Args:
    ///     name: Tag name to filter by.
    ///
    /// Returns:
    ///     List of matching child Tag instances.
    fn children_by_name(&self, name: &str) -> Vec<Self> {
        self.wrap_all(self.as_core().children_by_name(name))
    }

    /// Get child elements filtered by class name.
    ///
    /// Args:
    ///     class_name: Class name to filter by.
    ///
    /// Returns:
    ///     List of matching child Tag instances.
    fn children_by_class(&self, class_name: &str) -> Vec<Self> {
        self.wrap_all(self.as_core().children_by_class(class_name))
    }

    /// Extract text content from all descendants matching a CSS selector.
    ///
    /// Args:
    ///     selector: CSS selector string.
    ///
    /// Returns:
    ///     List of text strings, one per matching element.
    ///
    /// Raises:
    ///     ValueError: If the selector syntax is invalid.
    fn select_text(&self, selector: &str) -> PyResult<Vec<String>> {
        self.as_core().select_text(selector).map_err(IntoPyErr::into_py_err)
    }

    /// Extract attribute values from all descendants matching a CSS selector.
    ///
    /// Args:
    ///     selector: CSS selector string.
    ///     attr: Attribute name to extract.
    ///
    /// Returns:
    ///     List of attribute values (None for missing attributes).
    ///
    /// Raises:
    ///     ValueError: If the selector syntax is invalid.
    fn select_attr(&self, selector: &str, attr: &str) -> PyResult<Vec<Option<String>>> {
        self.as_core().select_attr(selector, attr).map_err(IntoPyErr::into_py_err)
    }

    // ==================== Python Special Methods ====================

    fn __repr__(&self) -> String {
        let name = self.name().unwrap_or_else(|| "?".to_string());
        format!("Tag('{name}')")
    }

    fn __str__(&self) -> String {
        self.outer_html()
    }

    /// Get attribute value using dict-like access.
    fn __getitem__(&self, name: &str) -> PyResult<String> {
        self.as_core()
            .get(name)
            .map(String::from)
            .ok_or_else(|| PyKeyError::new_err(format!("Attribute '{name}' not found")))
    }

    /// Check if attribute exists: "href" in tag
    fn __contains__(&self, name: &str) -> bool {
        self.has_attr(name)
    }

    /// A found element is true, also without child elements, which `__len__` alone would deny.
    #[expect(clippy::unused_self, reason = "Python calls __bool__ on the instance")]
    fn __bool__(&self) -> bool {
        true
    }

    /// Get number of child elements.
    fn __len__(&self) -> usize {
        self.as_core().children().count()
    }

    /// Iterate over child elements.
    fn __iter__(&self) -> PyTagIterator {
        PyTagIterator { children: self.children(), index: AtomicUsize::new(0) }
    }

    /// Compare two tags for equality (same document, same node).
    fn __eq__(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.soup, &other.soup) && self.id == other.id
    }

    fn __hash__(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        Arc::as_ptr(&self.soup).hash(&mut hasher);
        self.id.hash(&mut hasher);
        hasher.finish()
    }
}

impl Clone for PyTag {
    fn clone(&self) -> Self {
        Self { soup: Arc::clone(&self.soup), id: self.id }
    }
}

/// Iterator over child elements.
///
/// Frozen with an atomic cursor, so that threads sharing one iterator on free-threaded CPython
/// each receive distinct elements instead of a borrow error.
#[pyclass(frozen)]
pub struct PyTagIterator {
    children: Vec<PyTag>,
    index: AtomicUsize,
}

#[pymethods]
impl PyTagIterator {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&self) -> Option<PyTag> {
        // The cursor publishes no other memory, so relaxed ordering is enough.
        let index = self
            .index
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |i| {
                (i < self.children.len()).then(|| i + 1)
            })
            .ok()?;
        Some(self.children[index].clone())
    }
}
