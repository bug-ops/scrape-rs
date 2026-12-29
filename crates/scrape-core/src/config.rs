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
