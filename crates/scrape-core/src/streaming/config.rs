//! Configuration types for streaming parser.

const DEFAULT_MAX_MEMORY: usize = 64 << 20;

/// Configuration for streaming HTML parser.
///
/// Controls various aspects of the streaming parser behavior.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct StreamingConfig {
    /// Initial parsing buffer size in bytes, preallocated up to 1 MiB.
    pub buffer_size: usize,
    /// Whether to use strict HTML parsing rules.
    pub strict_mode: bool,
    /// Limit of the memory the parser holds, in bytes; 64 MiB by default.
    ///
    /// A [`write`](crate::StreamingSoup::write) or [`end`](crate::StreamingSoup::end) that needs
    /// more returns [`Error::StreamingMemoryLimit`](crate::Error::StreamingMemoryLimit), and the
    /// stream is unusable afterwards. Two things count:
    ///
    /// - an unfinished token that a handler has to see whole, held across chunks: a tag that a
    ///   selector can match, or a comment inside an element with a text handler. A tag that no
    ///   handler needs is not held;
    /// - every element that has not had its own end tag so far, up to 128 bytes each, whether or
    ///   not a selector matches it.
    ///
    /// The length of the document alone does not count. HTML that omits optional end tags does:
    /// about 524,000 open elements reach the default, for example that many `<li>x` in one list.
    /// Raise the limit with [`StreamingConfig::max_memory`](Self::max_memory) for such input.
    pub max_memory: usize,
}

impl Default for StreamingConfig {
    fn default() -> Self {
        Self { buffer_size: 8192, strict_mode: false, max_memory: DEFAULT_MAX_MEMORY }
    }
}

impl StreamingConfig {
    /// Creates a new streaming config with default values.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the initial parsing buffer size.
    ///
    /// At most 1 MiB is preallocated; the buffer grows as the input requires.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let config = StreamingConfig::new().buffer_size(16384);
    /// ```
    #[must_use]
    pub fn buffer_size(mut self, size: usize) -> Self {
        self.buffer_size = size;
        self
    }

    /// Sets the memory limit in bytes, see [`max_memory`](Self#structfield.max_memory).
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::StreamingConfig;
    ///
    /// let config = StreamingConfig::new().max_memory(256 * 1024 * 1024);
    /// assert_eq!(config.max_memory, 268_435_456);
    /// ```
    #[must_use]
    pub fn max_memory(mut self, bytes: usize) -> Self {
        self.max_memory = bytes;
        self
    }

    /// Enables or disables strict mode.
    ///
    /// In strict mode, parsing errors will fail immediately rather than
    /// attempting error recovery.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let config = StreamingConfig::new().strict_mode(true);
    /// ```
    #[must_use]
    pub fn strict_mode(mut self, strict: bool) -> Self {
        self.strict_mode = strict;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_streaming_config_default() {
        let config = StreamingConfig::default();
        assert_eq!(config.buffer_size, 8192);
        assert!(!config.strict_mode);
    }

    #[test]
    fn test_streaming_config_builder() {
        let config = StreamingConfig::new().buffer_size(16384).strict_mode(true);

        assert_eq!(config.buffer_size, 16384);
        assert!(config.strict_mode);
    }
}
