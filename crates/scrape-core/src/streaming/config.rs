//! Configuration types for streaming parser.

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
}

impl Default for StreamingConfig {
    fn default() -> Self {
        Self { buffer_size: 8192, strict_mode: false }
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
