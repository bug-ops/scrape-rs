//! Parse configuration shared by the parser and [`Soup`](crate::Soup).
//!
//! The defaults are written here only, so every interface that starts from
//! [`SoupConfig::default`] gets the same limits.

/// Configuration options for HTML parsing.
///
/// # Examples
///
/// ```rust
/// use scrape_core::SoupConfig;
///
/// let config = SoupConfig::builder().max_depth(256).strict_mode(false).build();
/// assert_eq!(config.max_depth, 256);
/// assert!(!config.include_comments);
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct SoupConfig {
    /// Maximum nesting depth of the DOM tree, 512 by default.
    ///
    /// Parsing returns [`ParseError::MaxDepthExceeded`](crate::ParseError::MaxDepthExceeded) if
    /// this limit is exceeded.
    pub max_depth: usize,
    /// Maximum number of attributes on one tag of an HTML document or fragment, 1024 by default.
    ///
    /// Parsing returns [`ParseError::TooManyAttributes`](crate::ParseError::TooManyAttributes) for
    /// a tag with more. In a tag longer than twice the limit in bytes, repeated names count too.
    /// XML and the streaming parser have no such limit.
    pub max_attributes: usize,
    /// Number of nodes an HTML parse may create beyond what the input accounts for, 100000 by
    /// default.
    ///
    /// Error recovery can make the HTML parser create more elements than the input holds. Each
    /// element costs one unit, plus one per attribute and per 64 bytes of attribute data, and half
    /// the input length is free, which covers the elements written in the source. Parsing returns
    /// [`ParseError::TooManyNodes`](crate::ParseError::TooManyNodes) once this allowance on top of
    /// it is spent. XML and the streaming parser have no such limit.
    pub max_extra_nodes: usize,
    /// Whether to fail on the first html5ever parse error instead of recovering.
    ///
    /// A missing doctype counts as an error.
    pub strict_mode: bool,
    /// Whether to preserve whitespace-only text nodes.
    pub preserve_whitespace: bool,
    /// Whether to include comment nodes.
    pub include_comments: bool,
}

impl Default for SoupConfig {
    fn default() -> Self {
        Self {
            max_depth: 512,
            max_attributes: 1024,
            max_extra_nodes: 100_000,
            strict_mode: false,
            preserve_whitespace: false,
            include_comments: false,
        }
    }
}

impl SoupConfig {
    /// Creates a builder that starts from the default configuration.
    #[must_use]
    pub fn builder() -> SoupConfigBuilder {
        SoupConfigBuilder::default()
    }
}

/// Builder for [`SoupConfig`].
///
/// # Examples
///
/// ```rust
/// use scrape_core::{SoupConfig, SoupConfigBuilder};
///
/// let builder: SoupConfigBuilder = SoupConfig::builder().preserve_whitespace(true);
/// assert!(builder.build().preserve_whitespace);
/// ```
#[derive(Debug, Default)]
pub struct SoupConfigBuilder {
    config: SoupConfig,
}

impl SoupConfigBuilder {
    /// Sets the maximum nesting depth.
    #[must_use]
    pub fn max_depth(mut self, depth: usize) -> Self {
        self.config.max_depth = depth;
        self
    }

    /// Sets the maximum number of attributes on one tag.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use std::assert_matches;
    ///
    /// use scrape_core::{ParseError, Soup, SoupConfig};
    ///
    /// let config = SoupConfig::builder().max_attributes(2).build();
    /// let result = Soup::parse_with_config("<a x y z></a>", config);
    /// assert_matches!(result, Err(ParseError::TooManyAttributes { max_attributes: 2, .. }));
    /// ```
    #[must_use]
    pub fn max_attributes(mut self, max: usize) -> Self {
        self.config.max_attributes = max;
        self
    }

    /// Sets the number of nodes a parse may create beyond what the input accounts for.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::SoupConfig;
    ///
    /// let config = SoupConfig::builder().max_extra_nodes(10_000).build();
    /// assert_eq!(config.max_extra_nodes, 10_000);
    /// ```
    #[must_use]
    pub fn max_extra_nodes(mut self, max: usize) -> Self {
        self.config.max_extra_nodes = max;
        self
    }

    /// Enables or disables strict parsing mode.
    #[must_use]
    pub fn strict_mode(mut self, strict: bool) -> Self {
        self.config.strict_mode = strict;
        self
    }

    /// Enables or disables whitespace preservation.
    #[must_use]
    pub fn preserve_whitespace(mut self, preserve: bool) -> Self {
        self.config.preserve_whitespace = preserve;
        self
    }

    /// Enables or disables comment inclusion.
    #[must_use]
    pub fn include_comments(mut self, include: bool) -> Self {
        self.config.include_comments = include;
        self
    }

    /// Builds the configuration.
    #[must_use]
    pub fn build(self) -> SoupConfig {
        self.config
    }
}
