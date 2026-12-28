//! Streaming HTML parser with typestate pattern.

use std::{
    borrow::Cow,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

use lol_html::{
    ElementContentHandlers, MemorySettings, Selector,
    errors::RewritingError,
    html_content::TextChunk,
    send::{Element, HtmlRewriter, SendHandlerTypes, Settings},
};

use crate::{
    Error, Result,
    streaming::{
        StreamingConfig, StreamingElement, StreamingFailure,
        handlers::{Handler, Registration},
    },
};

/// State markers for streaming parser typestate pattern.
pub mod state {
    /// Parser is idle and accepting handler registrations.
    #[derive(Debug)]
    pub struct Idle;
    /// Parser is actively processing chunks.
    #[derive(Debug)]
    pub struct Processing;
    /// Parser has finished processing.
    #[derive(Debug)]
    pub struct Finished;
}

/// Sealed trait for streaming states, tying each state to the data it owns.
mod private {
    pub trait Sealed {
        type Data;
    }
    impl Sealed for super::state::Idle {
        type Data = super::IdleData;
    }
    impl Sealed for super::state::Processing {
        type Data = super::ProcessingData;
    }
    impl Sealed for super::state::Finished {
        type Data = super::StreamingStats;
    }
}

/// Marker trait for valid streaming parser states.
pub trait StreamingState: private::Sealed {}
impl StreamingState for state::Idle {}
impl StreamingState for state::Processing {}
impl StreamingState for state::Finished {}

/// Ceiling for the eagerly reserved parsing buffer.
const MAX_PREALLOCATED_BUFFER: usize = 1 << 20;

type Sink = Box<dyn FnMut(&[u8]) + Send>;
type Rewriter = HtmlRewriter<'static, Sink>;
type ContentHandlers = ElementContentHandlers<'static, SendHandlerTypes>;

/// Data owned while handlers are being registered.
pub struct IdleData {
    config: StreamingConfig,
    handlers: Vec<Registration>,
}

/// Data owned while chunks are being written.
pub struct ProcessingData {
    rewriter: RewriterSlot,
    max_memory: usize,
    bytes_processed: usize,
    elements: Arc<AtomicUsize>,
    text_nodes: Arc<AtomicUsize>,
}

/// `lol_html` panics when a rewriter is reused after a fatal error, so a failed one is dropped.
enum RewriterSlot {
    Active(Box<Rewriter>),
    Failed,
}

impl RewriterSlot {
    /// Takes the rewriter out, leaving the slot failed until it is put back.
    fn take(&mut self) -> Result<Box<Rewriter>> {
        match std::mem::replace(self, Self::Failed) {
            Self::Active(rewriter) => Ok(rewriter),
            Self::Failed => {
                Err(Error::invalid_streaming_state("the stream failed on an earlier chunk"))
            }
        }
    }
}

/// Streaming HTML parser with typestate-enforced lifecycle.
///
/// This parser uses the typestate pattern to enforce correct usage at compile time:
/// - In `Idle` state: can register handlers
/// - In `Processing` state: can write chunks
/// - In `Finished` state: can access results
///
/// # State Transitions
///
/// ```text
/// StreamingSoup<Idle> --[start()]--> StreamingSoup<Processing> --[end()]--> StreamingSoup<Finished>
/// ```
///
/// # Examples
///
/// ```
/// use scrape_core::StreamingSoup;
///
/// let mut streaming = StreamingSoup::new();
/// streaming.on_element("a[href]", |el| {
///     assert_eq!(el.get_attribute("href").as_deref(), Some("test"));
///     Ok(())
/// })?;
///
/// let mut processor = streaming.start();
/// processor.write(b"<a hr")?;
/// processor.write(b"ef='test'>Link</a>")?;
/// let finished = processor.end()?;
/// assert_eq!(finished.stats().elements_count, 1);
/// # Ok::<(), scrape_core::Error>(())
/// ```
pub struct StreamingSoup<S: StreamingState = state::Idle> {
    data: S::Data,
}

/// Statistics collected during streaming parse.
#[derive(Debug, Clone, Default)]
pub struct StreamingStats {
    /// Total bytes processed.
    pub bytes_processed: usize,
    /// Number of element handler calls.
    pub elements_count: usize,
    /// Number of complete text nodes seen by text handlers.
    pub text_nodes_count: usize,
}

impl StreamingSoup<state::Idle> {
    /// Creates a new streaming parser with default configuration.
    #[must_use]
    pub fn new() -> Self {
        Self::with_config(StreamingConfig::default())
    }

    /// Creates a new streaming parser with the given configuration.
    #[must_use]
    pub fn with_config(config: StreamingConfig) -> Self {
        Self { data: IdleData { config, handlers: Vec::new() } }
    }

    fn register(&mut self, selector: &str, handler: Handler) -> Result<&mut Self> {
        let selector = selector
            .parse::<Selector>()
            .map_err(|e| Error::Streaming(StreamingFailure::selector(selector, e)))?;
        self.data.handlers.push((selector, handler));
        Ok(self)
    }

    /// Registers a handler for elements matching the given selector.
    ///
    /// Attribute selectors compare the value as written in the source, without decoding
    /// character references: `a[title="A & B"]` does not match `title="A &amp; B"`, although
    /// [`Soup`](crate::Soup) selectors and [`StreamingElement::get_attribute`] see `A & B`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Streaming`] if the selector is empty or unsupported.
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::StreamingSoup;
    ///
    /// let mut streaming = StreamingSoup::new();
    /// streaming.on_element("a", |el| el.set_attribute("rel", "noopener"))?;
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    pub fn on_element<F>(&mut self, selector: &str, handler: F) -> Result<&mut Self>
    where
        F: FnMut(&mut StreamingElement<'_, '_, '_>) -> Result<()> + Send + 'static,
    {
        self.register(selector, Handler::Element(Box::new(handler)))
    }

    /// Registers a handler for text within elements matching the selector.
    ///
    /// Attribute selectors compare undecoded values, as for [`on_element`](Self::on_element).
    /// One text node may arrive in several chunks. The text is passed as it appears in the
    /// source: character references such as `&amp;` are not decoded.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Streaming`] if the selector is empty or unsupported.
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::StreamingSoup;
    ///
    /// let mut streaming = StreamingSoup::new();
    /// streaming.on_text("p", |text| {
    ///     println!("{text}");
    ///     Ok(())
    /// })?;
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    pub fn on_text<F>(&mut self, selector: &str, handler: F) -> Result<&mut Self>
    where
        F: FnMut(&str) -> Result<()> + Send + 'static,
    {
        self.register(selector, Handler::Text(Box::new(handler)))
    }

    /// Registers a handler for the end tags of elements matching the given selector.
    ///
    /// Void and implicitly closed elements have no end tag and never reach the handler.
    /// Attribute selectors compare undecoded values, as for [`on_element`](Self::on_element).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Streaming`] if the selector is empty or unsupported.
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::StreamingSoup;
    ///
    /// let mut streaming = StreamingSoup::new();
    /// streaming.on_end_tag("div", |name| {
    ///     println!("{name}");
    ///     Ok(())
    /// })?;
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    pub fn on_end_tag<F>(&mut self, selector: &str, handler: F) -> Result<&mut Self>
    where
        F: FnMut(&str) -> Result<()> + Send + 'static,
    {
        self.register(selector, Handler::EndTag(Box::new(handler)))
    }

    /// Starts the streaming parser, discarding the rewritten output.
    #[must_use]
    pub fn start(self) -> StreamingSoup<state::Processing> {
        self.start_with_output(|_| {})
    }

    /// Starts the streaming parser, passing the rewritten output to `sink` as it is produced.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::mpsc;
    ///
    /// use scrape_core::StreamingSoup;
    ///
    /// let (sender, receiver) = mpsc::channel();
    /// let mut streaming = StreamingSoup::new();
    /// streaming.on_element("a", |el| el.set_attribute("rel", "noopener"))?;
    ///
    /// let mut processor =
    ///     streaming.start_with_output(move |bytes| sender.send(bytes.to_vec()).unwrap());
    /// processor.write(b"<a>L</a>")?;
    /// processor.end()?;
    ///
    /// let output: Vec<u8> = receiver.iter().flatten().collect();
    /// assert_eq!(output, b"<a rel=\"noopener\">L</a>");
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    #[must_use]
    pub fn start_with_output(
        self,
        sink: impl FnMut(&[u8]) + Send + 'static,
    ) -> StreamingSoup<state::Processing> {
        let IdleData { config, handlers } = self.data;
        let elements = Arc::new(AtomicUsize::new(0));
        let text_nodes = Arc::new(AtomicUsize::new(0));

        let mut settings = Settings::new_send()
            .with_strict(config.strict_mode)
            .with_memory_settings(
                MemorySettings::new()
                    // `lol_html` asserts that the preallocation fits in the limit.
                    .with_preallocated_parsing_buffer_size(
                        config.buffer_size.min(MAX_PREALLOCATED_BUFFER).min(config.max_memory),
                    )
                    .with_max_allowed_memory_usage(config.max_memory),
            )
            .with_adjust_charset_on_meta_tag(true);
        for (selector, handler) in handlers {
            let content_handlers = match handler {
                Handler::Element(handler) => element_handler(handler, Arc::clone(&elements)),
                Handler::Text(handler) => text_handler(handler, Arc::clone(&text_nodes)),
                Handler::EndTag(handler) => end_tag_handler(handler),
            };
            settings =
                settings.append_element_content_handler((Cow::Owned(selector), content_handlers));
        }

        let rewriter = Rewriter::new(settings, Box::new(sink));
        StreamingSoup {
            data: ProcessingData {
                rewriter: RewriterSlot::Active(Box::new(rewriter)),
                max_memory: config.max_memory,
                bytes_processed: 0,
                elements,
                text_nodes,
            },
        }
    }
}

fn element_handler(
    mut handler: super::handlers::ElementFn,
    calls: Arc<AtomicUsize>,
) -> ContentHandlers {
    ContentHandlers::default().element(move |el: &mut Element<'_, '_>| {
        calls.fetch_add(1, Ordering::Relaxed);
        handler(&mut StreamingElement::new(el))?;
        Ok(())
    })
}

fn text_handler(
    mut handler: super::handlers::TextFn,
    text_nodes: Arc<AtomicUsize>,
) -> ContentHandlers {
    ContentHandlers::default().text(move |chunk: &mut TextChunk<'_>| {
        if chunk.last_in_text_node() {
            text_nodes.fetch_add(1, Ordering::Relaxed);
        }
        if !chunk.as_str().is_empty() {
            handler(chunk.as_str())?;
        }
        Ok(())
    })
}

/// The end tag hook can only be installed per element, so the handler is shared between them.
fn end_tag_handler(handler: super::handlers::EndTagFn) -> ContentHandlers {
    let handler = Arc::new(Mutex::new(handler));
    ContentHandlers::default().element(move |el: &mut Element<'_, '_>| {
        let element_name = el.tag_name();
        if let Some(end_tag_handlers) = el.end_tag_handlers() {
            let handler = Arc::clone(&handler);
            end_tag_handlers.push(Box::new(move |end_tag| {
                let name = end_tag.name();
                // `lol_html` also runs this on the end tag of an ancestor that closes the element.
                if name == element_name {
                    (handler.lock().unwrap_or_else(PoisonError::into_inner))(&name)?;
                }
                Ok(())
            }));
        }
        Ok(())
    })
}

/// Returns a handler's own error unchanged and wraps everything else.
fn rewriting_error(error: RewritingError, max_memory: usize) -> Error {
    match error {
        RewritingError::MemoryLimitExceeded(_) => Error::StreamingMemoryLimit { max_memory },
        RewritingError::ContentHandlerError(source) => match source.downcast::<Error>() {
            Ok(error) => *error,
            Err(source) => Error::handler_error(source.to_string()),
        },
        other => Error::Streaming(StreamingFailure::rewriting(other)),
    }
}

impl StreamingSoup<state::Processing> {
    /// Writes a chunk of HTML to the streaming parser.
    ///
    /// Tags and text may be split anywhere between chunks.
    ///
    /// # Errors
    ///
    /// Returns a handler's error unchanged, [`Error::StreamingMemoryLimit`] if more than
    /// [`StreamingConfig::max_memory`](crate::StreamingConfig::max_memory) bytes are needed, or
    /// [`Error::Streaming`] if rewriting fails otherwise. The stream is unusable afterwards:
    /// every later call returns [`Error::InvalidStreamingState`].
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::StreamingSoup;
    ///
    /// let mut processor = StreamingSoup::new().start();
    /// processor.write(b"<div>content</div>")?;
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    pub fn write(&mut self, chunk: &[u8]) -> Result<()> {
        let mut rewriter = self.data.rewriter.take()?;
        self.data.bytes_processed += chunk.len();
        let max_memory = self.data.max_memory;
        rewriter.write(chunk).map_err(|error| rewriting_error(error, max_memory))?;
        self.data.rewriter = RewriterSlot::Active(rewriter);
        Ok(())
    }

    /// Writes multiple chunks to the streaming parser.
    ///
    /// # Errors
    ///
    /// Same as [`write`](Self::write).
    pub fn write_all<'a>(&mut self, chunks: impl Iterator<Item = &'a [u8]>) -> Result<()> {
        for chunk in chunks {
            self.write(chunk)?;
        }
        Ok(())
    }

    /// Flushes the remaining input and transitions to Finished state.
    ///
    /// # Errors
    ///
    /// Same as [`write`](Self::write).
    pub fn end(mut self) -> Result<StreamingSoup<state::Finished>> {
        let max_memory = self.data.max_memory;
        self.data.rewriter.take()?.end().map_err(|error| rewriting_error(error, max_memory))?;
        Ok(StreamingSoup {
            data: StreamingStats {
                bytes_processed: self.data.bytes_processed,
                elements_count: self.data.elements.load(Ordering::Relaxed),
                text_nodes_count: self.data.text_nodes.load(Ordering::Relaxed),
            },
        })
    }
}

impl StreamingSoup<state::Finished> {
    /// Returns statistics about the streaming parse.
    #[must_use]
    pub fn stats(&self) -> &StreamingStats {
        &self.data
    }
}

impl Default for StreamingSoup<state::Idle> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_streaming_soup_new() {
        let streaming = StreamingSoup::new();
        assert_eq!(streaming.data.config.buffer_size, 8192);
    }

    #[test]
    fn test_streaming_soup_with_config() {
        let config = StreamingConfig::new().buffer_size(16384);
        let streaming = StreamingSoup::with_config(config);
        assert_eq!(streaming.data.config.buffer_size, 16384);
    }

    #[test]
    fn test_state_transitions() {
        let mut streaming = StreamingSoup::new();
        assert!(streaming.on_element("div", |_el| Ok(())).is_ok());

        let mut processor = streaming.start();
        assert!(processor.write(b"<div>test</div>").is_ok());

        let finished = processor.end().unwrap();
        assert_eq!(finished.stats().bytes_processed, 15);
    }

    #[test]
    fn test_register_multiple_handlers() {
        let mut streaming = StreamingSoup::new();

        streaming.on_element("div", |_el| Ok(())).unwrap();
        streaming.on_text("p", |_text| Ok(())).unwrap();
        streaming.on_end_tag("p", |_name| Ok(())).unwrap();

        assert!(matches!(
            streaming.data.handlers.as_slice(),
            [(_, Handler::Element(_)), (_, Handler::Text(_)), (_, Handler::EndTag(_))]
        ));
    }

    #[test]
    fn test_invalid_selector() {
        let mut streaming = StreamingSoup::new();
        let result = streaming.on_element("", |_el| Ok(()));
        assert!(result.is_err());
    }

    #[test]
    fn test_unterminated_tag_counts_only_when_a_handler_needs_it() {
        let feed = |selector: &str| {
            let config = StreamingConfig::new().max_memory(64 * 1024);
            let mut streaming = StreamingSoup::with_config(config);
            streaming.on_element(selector, |_| Ok(())).unwrap();
            let mut processor = streaming.start();
            processor.write(b"<a title=\"").unwrap();
            (0..64).try_for_each(|_| processor.write(&[b'x'; 4096]))
        };

        assert!(matches!(feed("a"), Err(Error::StreamingMemoryLimit { max_memory: 65536 })));
        assert!(feed("p").is_ok());
    }

    #[test]
    fn test_limit_below_the_buffer_size_does_not_panic() {
        for max_memory in [0, 1, 100] {
            let mut streaming =
                StreamingSoup::with_config(StreamingConfig::new().max_memory(max_memory));
            streaming.on_element("p", |_| Ok(())).unwrap();
            let mut processor = streaming.start();

            let result = processor.write(b"<p><i>x").and_then(|()| processor.end().map(drop));

            assert!(
                matches!(result, Ok(()) | Err(Error::StreamingMemoryLimit { .. })),
                "{max_memory}: {result:?}"
            );
        }
    }

    #[test]
    fn test_oversized_buffer_is_clamped() {
        let config = StreamingConfig::new().buffer_size(usize::MAX);
        let mut processor = StreamingSoup::with_config(config).start();
        assert!(processor.write(b"<p>x</p>").is_ok());
        assert!(processor.end().is_ok());
    }

    #[test]
    fn test_write_all() {
        let streaming = StreamingSoup::new();
        let mut processor = streaming.start();

        let chunks = vec![b"<div>".as_slice(), b"test".as_slice(), b"</div>".as_slice()];
        assert!(processor.write_all(chunks.into_iter()).is_ok());

        let finished = processor.end().unwrap();
        assert_eq!(finished.stats().bytes_processed, 15);
    }

    #[test]
    fn test_streaming_stats_default() {
        let stats = StreamingStats::default();
        assert_eq!(stats.bytes_processed, 0);
        assert_eq!(stats.elements_count, 0);
        assert_eq!(stats.text_nodes_count, 0);
    }
}
