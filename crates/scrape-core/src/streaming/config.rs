//! Configuration types for streaming parser.

const DEFAULT_MAX_MEMORY: usize = 64 << 20;

/// What the streaming parser does when it needs more than
/// [`StreamingConfig::max_memory`] bytes.
///
/// # Examples
///
/// ```
/// use std::sync::{Arc, Mutex};
///
/// use scrape_core::{StreamingConfig, StreamingSoup, streaming::MemoryLimitAction};
///
/// let output = Arc::new(Mutex::new(Vec::new()));
/// let sink = Arc::clone(&output);
/// let config =
///     StreamingConfig::new().max_memory(4096).on_memory_limit(MemoryLimitAction::PassThrough);
/// let mut streaming = StreamingSoup::with_config(config);
/// streaming.on_element("a", |el| el.set_attribute("rel", "noopener"))?;
///
/// let mut processor =
///     streaming.start_with_output(move |bytes| sink.lock().unwrap().extend_from_slice(bytes));
/// processor.write(b"<a>1</a><a title='")?;
/// processor.write("y".repeat(8192).as_bytes())?;
/// assert!(processor.end()?.stats().passed_through);
///
/// let expected = format!("<a rel=\"noopener\">1</a><a title='{}", "y".repeat(8192));
/// assert_eq!(*output.lock().unwrap(), expected.as_bytes());
/// # Ok::<(), scrape_core::Error>(())
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MemoryLimitAction {
    /// The call returns [`Error::StreamingMemoryLimit`](crate::Error::StreamingMemoryLimit), and
    /// the stream is unusable afterwards.
    #[default]
    Fail,
    /// The rest of the document is copied to the output unchanged.
    ///
    /// Everything accepted and not yet emitted is written to the output as it is, later chunks
    /// follow it, [`write`](crate::StreamingSoup::write) and [`end`](crate::StreamingSoup::end)
    /// succeed, and no handler runs again, [`on_document_end`](crate::StreamingSoup::on_document_end)
    /// included. Only [`on_pass_through`](crate::StreamingSoup::on_pass_through) runs, once, at
    /// the switch. [`StreamingStats::passed_through`](crate::StreamingStats::passed_through) reports
    /// it. Without edits the output equals the input, except for text that a text handler reads:
    /// it is decoded and encoded again, so bytes that are malformed in the encoding, or are not
    /// the usual spelling of their character there, are not preserved. What is emitted of an
    /// element that a handler was removing or replacing at that moment is undefined.
    ///
    /// Do not use this with handlers that remove unsafe content: the rest of the document is not
    /// filtered, and whoever wrote the input can force the limit.
    PassThrough,
}

/// Configuration for streaming HTML parser.
///
/// Controls various aspects of the streaming parser behavior.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct StreamingConfig {
    /// Initial parsing buffer size in bytes, preallocated up to 1 MiB and a quarter of
    /// [`max_memory`](Self::max_memory).
    pub buffer_size: usize,
    /// Whether to use strict HTML parsing rules.
    pub strict_mode: bool,
    /// Limit of the memory the parser holds, in bytes; 64 MiB by default.
    ///
    /// A [`write`](crate::StreamingSoup::write) or [`end`](crate::StreamingSoup::end) that needs
    /// more returns [`Error::StreamingMemoryLimit`](crate::Error::StreamingMemoryLimit), and the
    /// stream is unusable afterwards, unless [`on_memory_limit`](Self::on_memory_limit()) is
    /// [`MemoryLimitAction::PassThrough`]. Two things count:
    ///
    /// - an unfinished token that a handler has to see whole, held across chunks: a tag that a
    ///   selector can match, or a comment inside an element with a text handler. With
    ///   [`on_comment`](crate::StreamingSoup::on_comment) every comment is held, and with
    ///   [`on_doctype`](crate::StreamingSoup::on_doctype) every doctype. A tag that no handler
    ///   needs is not held;
    /// - every element that has not had its own end tag so far, up to 128 bytes each, whether or
    ///   not a selector matches it.
    ///
    /// The text of a token that arrives whole in one `write`, with nothing held over from the call
    /// before, does not count: its memory is bounded by the chunk. The list of a tag's attributes
    /// still counts, so a tag with many attributes can reach a small limit however it arrives.
    /// While something is held, the whole next chunk is buffered behind it and counts.
    ///
    /// A limit below about 4 KiB can be too small even for a short document. A quarter of the
    /// limit at most is preallocated, see [`buffer_size`](Self::buffer_size).
    ///
    /// The length of the document alone does not count. HTML that omits optional end tags does:
    /// about 524,000 open elements reach the default, for example that many `<li>x` in one list.
    /// Raise the limit with [`StreamingConfig::max_memory`](Self::max_memory) for such input.
    ///
    /// A class, id or attribute value selector without a type (`.row`, `[title=x]`) makes the
    /// attributes of every tag count, so one large attribute anywhere can reach the limit; with a
    /// type (`p.row`) only the tags of that type count.
    pub max_memory: usize,
    /// Label of the encoding of the input, such as the charset of an HTTP `Content-Type` header;
    /// see [`StreamingConfig::encoding`](Self::encoding).
    pub encoding: Option<String>,
    /// What happens at the memory limit; [`MemoryLimitAction::Fail`] by default.
    pub on_memory_limit: MemoryLimitAction,
}

impl Default for StreamingConfig {
    fn default() -> Self {
        Self {
            buffer_size: 8192,
            strict_mode: false,
            max_memory: DEFAULT_MAX_MEMORY,
            encoding: None,
            on_memory_limit: MemoryLimitAction::default(),
        }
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
    /// At most 1 MiB, and at most a quarter of the memory limit, is preallocated; the buffer
    /// grows as the input requires.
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

    /// Sets the label of the encoding of the input.
    ///
    /// The order is: byte order mark, this label, a `meta` declaration, UTF-8. A label or a byte
    /// order mark turns the `meta` declaration off. A label that names no encoding is ignored.
    ///
    /// The streaming parser only reads ASCII-compatible encodings: with UTF-16, ISO-2022-JP or
    /// the replacement encoding, by label or byte order mark, the
    /// [`write`](crate::StreamingSoup::write) or [`end`](crate::StreamingSoup::end) that decides
    /// the encoding returns [`Error::Streaming`](crate::Error::Streaming).
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::StreamingConfig;
    ///
    /// let config = StreamingConfig::new().encoding("windows-1251");
    /// assert_eq!(config.encoding.as_deref(), Some("windows-1251"));
    /// ```
    #[must_use]
    pub fn encoding(mut self, label: impl Into<String>) -> Self {
        self.encoding = Some(label.into());
        self
    }

    /// Sets what happens at the memory limit.
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::{StreamingConfig, streaming::MemoryLimitAction};
    ///
    /// let config = StreamingConfig::new().on_memory_limit(MemoryLimitAction::PassThrough);
    /// assert_eq!(config.on_memory_limit, MemoryLimitAction::PassThrough);
    /// ```
    #[must_use]
    pub fn on_memory_limit(mut self, action: MemoryLimitAction) -> Self {
        self.on_memory_limit = action;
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
