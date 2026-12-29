//! Python wrapper for Soup document.

use std::{path::PathBuf, sync::Arc};

use pyo3::prelude::*;
use scrape_core::{EncodingReport, ParseError, Soup, TextOptions};

use crate::{
    config::PySoupConfig,
    encoding::{PyEncodingReport, decode_options},
    error::IntoPyErr,
    selector::PyCompiledSelector,
    tag::PyTag,
};

/// A parsed HTML document.
///
/// Example:
///     >>> from scrape_rs import Soup
///     >>> soup = Soup("<div>Hello</div>")
///     >>> print(soup.find("div").text)
///     Hello
#[pyclass(name = "Soup", frozen)]
pub struct PySoup {
    inner: Arc<Soup>,
    /// Set for byte input only.
    encoding: Option<EncodingReport>,
}

#[pymethods]
impl PySoup {
    /// Parse an HTML string into a Soup document.
    ///
    /// Args:
    ///     html: HTML string to parse.
    ///     config: Optional parsing configuration.
    ///
    /// Returns:
    ///     A new Soup instance.
    #[new]
    #[pyo3(signature = (html, config=None))]
    fn new(py: Python<'_>, html: &str, config: Option<&PySoupConfig>) -> PyResult<Self> {
        let core_config = config.map_or_default(PySoupConfig::to_core);

        Self::parse_detached(py, || Soup::parse_with_config(html, core_config))
    }

    /// Parse HTML from a file.
    ///
    /// Args:
    ///     path: Path to the HTML file, as `str` or `os.PathLike[str]`.
    ///     config: Optional parsing configuration.
    ///
    /// Returns:
    ///     A new Soup instance.
    ///
    /// Raises:
    ///     ValueError: If the file cannot be read.
    #[staticmethod]
    #[pyo3(signature = (path, config=None))]
    fn from_file(py: Python<'_>, path: PathBuf, config: Option<&PySoupConfig>) -> PyResult<Self> {
        let html = py.detach(|| std::fs::read_to_string(path)).map_err(|e| {
            pyo3::exceptions::PyValueError::new_err(format!("Failed to read file: {e}"))
        })?;
        Self::new(py, &html, config)
    }

    /// Parse HTML from bytes, detecting their encoding.
    ///
    /// The encoding is chosen by the first rule that applies: byte order mark,
    /// `encoding`, `meta` declaration in the first 1024 bytes, `fallback`.
    /// A label that names no encoding is ignored.
    ///
    /// Args:
    ///     data: Bytes of the document.
    ///     encoding: Label from the transport, such as the charset of a
    ///         Content-Type header.
    ///     fallback: Encoding used when nothing declares one (default: UTF-8 if
    ///         the input is valid UTF-8, windows-1252 otherwise).
    ///     config: Optional parsing configuration.
    ///
    /// Returns:
    ///     A new Soup instance whose `encoding` says how the bytes were decoded.
    ///
    /// Raises:
    ///     ValueError: If the document fails to parse.
    #[staticmethod]
    #[pyo3(signature = (data, encoding=None, *, fallback=None, config=None))]
    fn from_bytes(
        py: Python<'_>,
        data: &[u8],
        encoding: Option<&str>,
        fallback: Option<&str>,
        config: Option<&PySoupConfig>,
    ) -> PyResult<Self> {
        let core_config = config.map_or_default(PySoupConfig::to_core);
        let options = decode_options(encoding, fallback);

        let decoded = py
            .detach(|| Soup::parse_bytes(data, &options, core_config))
            .map_err(IntoPyErr::into_py_err)?;
        Ok(Self::from_decoded(decoded))
    }

    /// Parse an HTML fragment from bytes, detecting their encoding.
    ///
    /// Args:
    ///     data: Bytes of the fragment.
    ///     encoding: As for `from_bytes`.
    ///     context: Optional context element name (default: "body").
    ///     fallback: As for `from_bytes`.
    ///     config: Optional parsing configuration.
    ///
    /// Returns:
    ///     A new Soup instance whose `encoding` says how the bytes were decoded.
    ///
    /// Raises:
    ///     ValueError: If the fragment fails to parse.
    // ASSUMPTION: `context` is keyword-only, so it cannot be taken for a label.
    #[staticmethod]
    #[pyo3(signature = (data, encoding=None, *, context=None, fallback=None, config=None))]
    fn parse_fragment_bytes(
        py: Python<'_>,
        data: &[u8],
        encoding: Option<&str>,
        context: Option<&str>,
        fallback: Option<&str>,
        config: Option<&PySoupConfig>,
    ) -> PyResult<Self> {
        let core_config = config.map_or_default(PySoupConfig::to_core);
        let options = decode_options(encoding, fallback);
        let context = context.unwrap_or("body");

        let decoded = py
            .detach(|| Soup::parse_fragment_bytes(data, &options, context, core_config))
            .map_err(IntoPyErr::into_py_err)?;
        Ok(Self::from_decoded(decoded))
    }

    /// Parse an XML document; names and their case are kept as written.
    ///
    /// Args:
    ///     xml: XML string to parse.
    ///     config: Optional parsing configuration. In strict mode malformed input
    ///         is an error; otherwise the parser recovers.
    ///
    /// Returns:
    ///     A new Soup instance.
    ///
    /// Raises:
    ///     ValueError: If nesting exceeds `max_depth`, or in strict mode on
    ///         malformed input.
    #[staticmethod]
    #[pyo3(signature = (xml, config=None))]
    fn parse_xml(py: Python<'_>, xml: &str, config: Option<&PySoupConfig>) -> PyResult<Self> {
        let core_config = config.map_or_default(PySoupConfig::to_core);

        Self::parse_detached(py, || Soup::parse_xml(xml, core_config))
    }

    /// Get how the document was decoded.
    ///
    /// Returns:
    ///     The report for a document parsed from bytes, otherwise None.
    #[getter]
    fn encoding(&self) -> Option<PyEncodingReport> {
        self.encoding.map(PyEncodingReport)
    }

    /// Get the text of the document with a separator and per-piece stripping.
    ///
    /// Args:
    ///     separator: Text put between two pieces.
    ///     strip: Trim each piece and skip the empty ones.
    ///
    /// Returns:
    ///     The joined text; with the defaults it equals `text`.
    #[pyo3(signature = (separator="", strip=false))]
    fn get_text(&self, separator: &str, strip: bool) -> String {
        self.inner.text_with(&TextOptions::new().separator(separator).strip(strip))
    }

    /// Find the first element matching a CSS selector.
    ///
    /// Args:
    ///     selector: CSS selector string.
    ///
    /// Returns:
    ///     The first matching Tag, or None if not found.
    ///
    /// Raises:
    ///     ValueError: If the selector syntax is invalid.
    fn find(&self, selector: &str) -> PyResult<Option<PyTag>> {
        self.inner
            .find(selector)
            .map_err(IntoPyErr::into_py_err)
            .map(|opt| opt.map(|tag| PyTag::new(Arc::clone(&self.inner), tag.node_id())))
    }

    /// Find all elements matching a CSS selector.
    ///
    /// Args:
    ///     selector: CSS selector string.
    ///
    /// Returns:
    ///     List of matching Tag instances.
    ///
    /// Raises:
    ///     ValueError: If the selector syntax is invalid.
    fn find_all(&self, selector: &str) -> PyResult<Vec<PyTag>> {
        self.inner.find_all(selector).map_err(IntoPyErr::into_py_err).map(|tags| {
            tags.into_iter().map(|tag| PyTag::new(Arc::clone(&self.inner), tag.node_id())).collect()
        })
    }

    /// Find all elements matching a CSS selector (alias for find_all).
    ///
    /// Args:
    ///     selector: CSS selector string.
    ///
    /// Returns:
    ///     List of matching Tag instances.
    fn select(&self, selector: &str) -> PyResult<Vec<PyTag>> {
        self.find_all(selector)
    }

    /// Find the first element using a pre-compiled selector.
    ///
    /// Args:
    ///     selector: A CompiledSelector instance.
    ///
    /// Returns:
    ///     The first matching Tag, or None if not found.
    fn find_compiled(&self, selector: &PyCompiledSelector) -> Option<PyTag> {
        self.inner
            .find_compiled(&selector.inner)
            .map(|tag| PyTag::new(Arc::clone(&self.inner), tag.node_id()))
    }

    /// Find all elements using a pre-compiled selector.
    ///
    /// Args:
    ///     selector: A CompiledSelector instance.
    ///
    /// Returns:
    ///     List of matching Tag instances.
    fn select_compiled(&self, selector: &PyCompiledSelector) -> Vec<PyTag> {
        self.inner
            .select_compiled(&selector.inner)
            .into_iter()
            .map(|tag| PyTag::new(Arc::clone(&self.inner), tag.node_id()))
            .collect()
    }

    /// Parse an HTML fragment without wrapping in html/body tags.
    ///
    /// Args:
    ///     html: HTML fragment to parse.
    ///     context: Optional context element name (default: "body").
    ///     config: Optional parsing configuration.
    ///
    /// Returns:
    ///     A new Soup instance.
    #[staticmethod]
    #[pyo3(signature = (html, context=None, config=None))]
    fn parse_fragment(
        py: Python<'_>,
        html: &str,
        context: Option<&str>,
        config: Option<&PySoupConfig>,
    ) -> PyResult<Self> {
        let core_config = config.map_or_default(PySoupConfig::to_core);
        let context = context.unwrap_or("body");

        Self::parse_detached(py, || Soup::parse_fragment_with_config(html, context, core_config))
    }

    /// Extract text content from all elements matching a CSS selector.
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
        self.inner.select_text(selector).map_err(IntoPyErr::into_py_err)
    }

    /// Extract attribute values from all elements matching a CSS selector.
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
        self.inner.select_attr(selector, attr).map_err(IntoPyErr::into_py_err)
    }

    /// Get the root element of the document.
    ///
    /// Returns:
    ///     The root Tag (usually <html>), or None for empty documents.
    #[getter]
    fn root(&self) -> Option<PyTag> {
        self.inner.root().map(|tag| PyTag::new(Arc::clone(&self.inner), tag.node_id()))
    }

    /// Get the document title.
    ///
    /// Returns:
    ///     The title text, or None if no <title> element exists.
    #[getter]
    fn title(&self) -> Option<String> {
        self.inner.title()
    }

    /// Get the text content of the entire document.
    ///
    /// Returns:
    ///     All text content with HTML tags stripped.
    // PyO3 would generate the same wrapper for a getter named `text` and `get_text`.
    #[getter(text)]
    fn text_content(&self) -> String {
        self.inner.text()
    }

    /// Get the HTML representation of the document.
    ///
    /// Returns:
    ///     The document as an HTML string.
    fn to_html(&self) -> String {
        self.inner.to_html()
    }

    fn __repr__(&self) -> String {
        let node_count = self.inner.document().len();
        format!("Soup(nodes={node_count})")
    }

    fn __str__(&self) -> String {
        self.to_html()
    }

    fn __len__(&self) -> usize {
        self.inner.document().len()
    }
}

impl PySoup {
    /// Wraps a document that was not decoded from bytes.
    pub(crate) fn from_core(soup: Soup) -> Self {
        Self { inner: Arc::new(soup), encoding: None }
    }

    /// Wraps a document that was decoded from bytes.
    pub(crate) fn from_decoded((soup, report): (Soup, EncodingReport)) -> Self {
        Self { inner: Arc::new(soup), encoding: Some(report) }
    }

    /// Runs a parse detached from the interpreter, so that other Python threads keep running.
    fn parse_detached(
        py: Python<'_>,
        parse: impl FnOnce() -> Result<Soup, ParseError> + Send,
    ) -> PyResult<Self> {
        let soup = py.detach(parse).map_err(IntoPyErr::into_py_err)?;
        Ok(Self::from_core(soup))
    }
}
