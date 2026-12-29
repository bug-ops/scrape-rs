//! Configuration options for HTML parsing.

use pyo3::prelude::*;

/// Configuration options for HTML parsing.
///
/// Example:
///     >>> config = SoupConfig(max_depth=256, strict_mode=True)
///     >>> soup = Soup("<div>Hello</div>", config=config)
#[pyclass(name = "SoupConfig")]
#[derive(Debug, Clone)]
pub struct PySoupConfig {
    /// Maximum nesting depth for DOM tree (default: 512).
    #[pyo3(get, set)]
    pub max_depth: usize,

    /// Enable strict parsing mode (default: false).
    #[pyo3(get, set)]
    pub strict_mode: bool,

    /// Preserve whitespace-only text nodes (default: false).
    #[pyo3(get, set)]
    pub preserve_whitespace: bool,

    /// Include comment nodes in DOM (default: false).
    #[pyo3(get, set)]
    pub include_comments: bool,

    /// Maximum number of attributes on one tag of HTML input (default: 1024).
    #[pyo3(get, set)]
    pub max_attributes: usize,

    /// Number of nodes an HTML parse may create beyond what the input accounts for
    /// (default: 100000).
    #[pyo3(get, set)]
    pub max_extra_nodes: usize,
}

#[pymethods]
impl PySoupConfig {
    /// Create a new configuration with optional parameters.
    ///
    /// Args:
    ///     max_depth: Maximum nesting depth for DOM tree.
    ///     strict_mode: Enable strict parsing mode.
    ///     preserve_whitespace: Preserve whitespace-only text nodes.
    ///     include_comments: Include comment nodes in DOM.
    ///     max_attributes: Maximum number of attributes on one tag of HTML input.
    ///     max_extra_nodes: Number of nodes an HTML parse may create beyond what the input
    ///         accounts for.
    #[new]
    #[pyo3(
        signature = (
            max_depth = scrape_core::SoupConfig::default().max_depth,
            strict_mode = scrape_core::SoupConfig::default().strict_mode,
            preserve_whitespace = scrape_core::SoupConfig::default().preserve_whitespace,
            include_comments = scrape_core::SoupConfig::default().include_comments,
            max_attributes = scrape_core::SoupConfig::default().max_attributes,
            max_extra_nodes = scrape_core::SoupConfig::default().max_extra_nodes
        ),
        text_signature = "(max_depth=512, strict_mode=False, preserve_whitespace=False, \
                          include_comments=False, max_attributes=1024, max_extra_nodes=100000)"
    )]
    fn new(
        max_depth: usize,
        strict_mode: bool,
        preserve_whitespace: bool,
        include_comments: bool,
        max_attributes: usize,
        max_extra_nodes: usize,
    ) -> Self {
        Self {
            max_depth,
            strict_mode,
            preserve_whitespace,
            include_comments,
            max_attributes,
            max_extra_nodes,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "SoupConfig(max_depth={}, strict_mode={}, preserve_whitespace={}, \
             include_comments={}, max_attributes={}, max_extra_nodes={})",
            self.max_depth,
            self.strict_mode,
            self.preserve_whitespace,
            self.include_comments,
            self.max_attributes,
            self.max_extra_nodes
        )
    }
}

impl PySoupConfig {
    /// Convert to core SoupConfig.
    pub fn to_core(&self) -> scrape_core::SoupConfig {
        scrape_core::SoupConfig::builder()
            .max_depth(self.max_depth)
            .strict_mode(self.strict_mode)
            .preserve_whitespace(self.preserve_whitespace)
            .include_comments(self.include_comments)
            .max_attributes(self.max_attributes)
            .max_extra_nodes(self.max_extra_nodes)
            .build()
    }
}
