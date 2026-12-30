//! Streaming HTML parser with typestate pattern.

use std::{
    borrow::Cow,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use encoding_rs::Encoding;
use lol_html::{
    AsciiCompatibleEncoding, ElementContentHandlers, MemorySettings,
    errors::RewritingError,
    html_content::TextChunk,
    send::{Element, HtmlRewriter, SendHandlerTypes, Settings},
};

use crate::{
    Error, Result,
    streaming::{
        MemoryLimitAction, StreamingComment, StreamingConfig, StreamingDoctype,
        StreamingDocumentEnd, StreamingElement, StreamingEndTag, StreamingFailure,
        StreamingPassThrough,
        document::{DocumentHandlers, PassThroughFn, pass_through_hook},
        element::PendingEndTags,
        handlers::{Handler, Registration},
        selector::{StartTags, StreamingSelector, Verification},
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
type SharedSink = Arc<Mutex<Sink>>;

/// What a stream that passes through at the memory limit keeps beside its rewriter.
struct Bypass {
    /// The output, which takes over from the rewriter.
    sink: SharedSink,
    /// What a pass-through handler returned; the rewriter's hook gives it no way back.
    failure: Arc<Mutex<Option<Error>>>,
}
type ContentHandlers = ElementContentHandlers<'static, SendHandlerTypes>;

/// Everything registered before the first write.
#[derive(Default)]
struct Handlers {
    elements: Vec<Registration>,
    document: DocumentHandlers,
    pass_through: Vec<PassThroughFn>,
}

/// Data owned while handlers are being registered.
pub struct IdleData {
    config: StreamingConfig,
    handlers: Handlers,
}

/// Data owned while chunks are being written.
pub struct ProcessingData {
    /// `None` once a call has failed: `lol_html` panics when a rewriter is reused after a fatal
    /// error, so a failed one is dropped.
    stage: Option<Stage>,
    bytes_processed: usize,
    counters: Counters,
}

#[derive(Clone, Default)]
struct Counters {
    elements: Arc<AtomicUsize>,
    text_nodes: Arc<AtomicUsize>,
}

/// What the verification of a registration decided, read by its own handler.
#[derive(Clone, Default)]
struct Verdict {
    /// Whether the element whose start tag is being handled matches.
    current: Arc<AtomicBool>,
    /// Matching elements that are still open, counted for text handlers only.
    open: Arc<AtomicUsize>,
}

impl Verdict {
    fn rejects_element(verdict: Option<&Self>) -> bool {
        verdict.is_some_and(|verdict| !verdict.current.load(Ordering::Relaxed))
    }

    fn rejects_text(verdict: Option<&Self>) -> bool {
        verdict.is_some_and(|verdict| verdict.open.load(Ordering::Relaxed) == 0)
    }
}

/// Where the chunks of a live stream go.
enum Stage {
    /// The encoding, and with it the rewriter, depends on a byte order mark that may still be
    /// incomplete.
    Unbuilt(Box<Unbuilt>),
    Rewriting {
        rewriter: Box<Rewriter>,
        /// Present if the output takes over at the memory limit.
        bypass: Option<Bypass>,
        max_memory: usize,
        start_tags: Arc<Mutex<StartTags>>,
        pending_end_tags: PendingEndTags,
    },
    /// The memory limit was reached and the rest of the input is copied to the output.
    PassingThrough(SharedSink),
}

struct Unbuilt {
    config: StreamingConfig,
    handlers: Handlers,
    counters: Counters,
    sink: Sink,
    /// Bytes received so far, all of them part of a possible byte order mark.
    held: Vec<u8>,
}

fn failed_stream() -> Error {
    Error::invalid_streaming_state("the stream failed on an earlier chunk")
}

fn may_become_byte_order_mark(head: &[u8]) -> bool {
    [&b"\xef\xbb\xbf"[..], b"\xff\xfe", b"\xfe\xff"]
        .iter()
        .any(|mark| head.len() < mark.len() && mark.starts_with(head))
}

/// The encoding that a byte order mark or the label of the caller declares, in that order.
fn declared_encoding(head: &[u8], label: Option<&str>) -> Result<Option<AsciiCompatibleEncoding>> {
    Encoding::for_bom(head)
        .map(|(encoding, _)| encoding)
        .or_else(|| Encoding::for_label(label?.as_bytes()))
        .map(|encoding| {
            AsciiCompatibleEncoding::new(encoding)
                .ok_or_else(|| Error::Streaming(StreamingFailure::encoding(encoding.name())))
        })
        .transpose()
}

fn emit(sink: &SharedSink, bytes: &[u8]) {
    (sink.lock().unwrap_or_else(PoisonError::into_inner))(bytes);
}

impl Unbuilt {
    /// Builds the rewriter for an input that starts with `head`, which is not written yet.
    fn build(self, head: &[u8]) -> Result<Stage> {
        let Self { config, handlers, counters, sink, .. } = self;
        let encoding = declared_encoding(head, config.encoding.as_deref())?;
        let (sink, bypass): (Sink, Option<Bypass>) = match config.on_memory_limit {
            MemoryLimitAction::Fail => (sink, None),
            MemoryLimitAction::PassThrough => {
                let shared = Arc::new(Mutex::new(sink));
                let bypass = Bypass { sink: Arc::clone(&shared), failure: Arc::default() };
                (Box::new(move |bytes: &[u8]| emit(&shared, bytes)), Some(bypass))
            }
        };

        let mut settings = Settings::new_send()
            .with_strict(config.strict_mode)
            .with_memory_settings(
                MemorySettings::new()
                    // `lol_html` counts the preallocation against the limit and asserts that it
                    // fits, so it gets a share that leaves room for the rest.
                    .with_preallocated_parsing_buffer_size(
                        config.buffer_size.min(MAX_PREALLOCATED_BUFFER).min(config.max_memory / 4),
                    )
                    .with_max_allowed_memory_usage(config.max_memory)
                    .with_graceful_bail_out_on_memory_limit_exceeded(bypass.is_some()),
            )
            .with_adjust_charset_on_meta_tag(encoding.is_none());
        if let Some(encoding) = encoding {
            settings = settings.with_encoding(encoding);
        }
        // Every verification is registered before every handler, so that it sees the element
        // as the input has it, before any handler edits it.
        let verifications =
            handlers.elements.iter().filter_map(|(selector, _)| selector.verification.as_ref());
        let start_tags = Arc::new(Mutex::new(StartTags::new(verifications)));
        let mut registrations = Vec::with_capacity(handlers.elements.len());
        for (StreamingSelector { matched, verification }, handler) in handlers.elements {
            let verdict = verification.as_ref().map(|_| Verdict::default());
            if let Some((verification, verdict)) = verification.zip(verdict.clone()) {
                let count_open = matches!(handler, Handler::Text(_));
                let verifying =
                    verifying_handler(verification, Arc::clone(&start_tags), verdict, count_open);
                settings = settings
                    .append_element_content_handler((Cow::Owned(matched.clone()), verifying));
            }
            registrations.push((matched, handler, verdict));
        }
        let pending_end_tags = PendingEndTags::default();
        for (matched, handler, verdict) in registrations {
            let content_handlers = match handler {
                Handler::Element(handler) => element_handler(
                    handler,
                    Arc::clone(&counters.elements),
                    verdict,
                    pending_end_tags.clone(),
                ),
                Handler::Text(handler) => {
                    text_handler(handler, Arc::clone(&counters.text_nodes), verdict)
                }
                Handler::EndTag(handler) => end_tag_handler(handler, verdict),
            };
            settings =
                settings.append_element_content_handler((Cow::Owned(matched), content_handlers));
        }
        if let Some(document_handlers) = handlers.document.into_content_handlers() {
            settings = settings.append_document_content_handler(document_handlers);
        }
        if let Some(bypass) = &bypass {
            let hook = pass_through_hook(handlers.pass_through, Arc::clone(&bypass.failure));
            settings = settings.append_bail_out_handler(hook);
        }

        Ok(Stage::Rewriting {
            rewriter: Box::new(Rewriter::new(settings, sink)),
            bypass,
            max_memory: config.max_memory,
            start_tags,
            pending_end_tags,
        })
    }
}

impl Stage {
    fn write(self, chunk: &[u8]) -> Result<Self> {
        match self {
            Self::Unbuilt(mut unbuilt) => {
                let head = if unbuilt.held.is_empty() {
                    Cow::Borrowed(chunk)
                } else {
                    unbuilt.held.extend_from_slice(chunk);
                    Cow::Owned(std::mem::take(&mut unbuilt.held))
                };
                if may_become_byte_order_mark(&head) {
                    unbuilt.held = head.into_owned();
                    Ok(Self::Unbuilt(unbuilt))
                } else {
                    unbuilt.build(&head)?.write(&head)
                }
            }
            Self::Rewriting { mut rewriter, bypass, max_memory, start_tags, pending_end_tags } => {
                match rewriter.write(chunk) {
                    Ok(()) => {
                        start_tags.lock().unwrap_or_else(PoisonError::into_inner).forget();
                        Ok(Self::Rewriting {
                            rewriter,
                            bypass,
                            max_memory,
                            start_tags,
                            pending_end_tags,
                        })
                    }
                    Err(error) => {
                        pass_through_after(error, bypass, max_memory).map(Self::PassingThrough)
                    }
                }
            }
            Self::PassingThrough(sink) => {
                emit(&sink, chunk);
                Ok(Self::PassingThrough(sink))
            }
        }
    }

    /// Flushes what is held, returning whether the memory limit made the stream pass through.
    fn end(self) -> Result<bool> {
        match self {
            Self::Unbuilt(mut unbuilt) => {
                let head = std::mem::take(&mut unbuilt.held);
                let stage = unbuilt.build(&head)?;
                if head.is_empty() { stage.end() } else { stage.write(&head)?.end() }
            }
            Self::Rewriting { rewriter, bypass, max_memory, pending_end_tags, .. } => {
                match rewriter.end() {
                    Ok(()) => pending_end_tags.check().map(|()| false),
                    Err(error) => pass_through_after(error, bypass, max_memory).map(|_| true),
                }
            }
            Self::PassingThrough(_) => Ok(true),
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
    /// Whether the memory limit was reached and the rest of the input was copied to the output
    /// unchanged, see [`MemoryLimitAction::PassThrough`].
    pub passed_through: bool,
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
        Self { data: IdleData { config, handlers: Handlers::default() } }
    }

    fn register(&mut self, selector: &str, handler: Handler) -> Result<&mut Self> {
        let selector = StreamingSelector::parse(selector)?;
        self.data.handlers.elements.push((selector, handler));
        Ok(self)
    }

    /// Registers a handler for elements matching the given selector.
    ///
    /// An element is matched from its start tag alone, so a selector that depends on other
    /// elements, with a combinator or a pseudo-class such as `:first-child`, is rejected.
    /// Character references in attribute, class and id values are decoded before the
    /// comparison, as in [`Soup`](crate::Soup): `[title="A & B"]` matches `title="A &amp; B"`.
    ///
    /// Two limits apply:
    ///
    /// - a non-ASCII value in the selector matches reliably only if the page is UTF-8 or the
    ///   encoding comes from [`StreamingConfig::encoding`] or a byte order mark. With an encoding
    ///   declared in `meta` alone it can miss or match wrongly;
    /// - a class, id or value selector without a type, such as `.row` or `[title=x]`, makes the
    ///   attributes of every tag count against
    ///   [`StreamingConfig::max_memory`](crate::StreamingConfig::max_memory).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Streaming`] if the selector is empty, unsupported or depends on other
    /// elements. Nothing is registered then.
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
    /// Selectors are matched as for [`on_element`](Self::on_element).
    /// One text node may arrive in several chunks. The text is passed as it appears in the
    /// source: character references such as `&amp;` are not decoded.
    ///
    /// # Errors
    ///
    /// Same as [`on_element`](Self::on_element).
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
    /// The handler runs once per matching element, with its own end tag, and can
    /// [insert](StreamingEndTag) content around it. Void and implicitly closed elements have no
    /// end tag and never reach the handler. Selectors are matched as for
    /// [`on_element`](Self::on_element).
    ///
    /// # Errors
    ///
    /// Same as [`on_element`](Self::on_element).
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::StreamingSoup;
    ///
    /// let mut streaming = StreamingSoup::new();
    /// streaming.on_end_tag("div", |end| {
    ///     println!("{}", end.tag_name());
    ///     Ok(())
    /// })?;
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    pub fn on_end_tag<F>(&mut self, selector: &str, handler: F) -> Result<&mut Self>
    where
        F: FnMut(&mut StreamingEndTag) -> Result<()> + Send + 'static,
    {
        self.register(selector, Handler::EndTag(Box::new(handler)))
    }

    /// Registers a handler for the doctype declaration.
    ///
    /// Several handlers run in registration order. An error of one ends the stream like an error
    /// of an element handler.
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::StreamingSoup;
    ///
    /// let mut streaming = StreamingSoup::new();
    /// streaming.on_doctype(|doctype| {
    ///     println!("{:?}", doctype.public_id());
    ///     Ok(())
    /// });
    /// ```
    pub fn on_doctype<F>(&mut self, handler: F) -> &mut Self
    where
        F: FnMut(&StreamingDoctype) -> Result<()> + Send + 'static,
    {
        self.data.handlers.document.doctype.push(Box::new(handler));
        self
    }

    /// Registers a handler for every comment of the document.
    ///
    /// Several handlers run in registration order on the same comment, and the last edit wins.
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::StreamingSoup;
    ///
    /// let mut streaming = StreamingSoup::new();
    /// streaming.on_comment(|comment| {
    ///     comment.remove();
    ///     Ok(())
    /// });
    /// ```
    pub fn on_comment<F>(&mut self, handler: F) -> &mut Self
    where
        F: FnMut(&mut StreamingComment) -> Result<()> + Send + 'static,
    {
        self.data.handlers.document.comment.push(Box::new(handler));
        self
    }

    /// Registers a handler that runs once, inside [`end`](StreamingSoup::end), and can append to
    /// the output.
    ///
    /// It does not run if the stream [passed the input through](MemoryLimitAction::PassThrough).
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::{ContentType, StreamingSoup};
    ///
    /// let mut streaming = StreamingSoup::new();
    /// streaming.on_document_end(|end| {
    ///     end.append("<!-- end -->", ContentType::Html);
    ///     Ok(())
    /// });
    /// ```
    pub fn on_document_end<F>(&mut self, handler: F) -> &mut Self
    where
        F: FnOnce(&mut StreamingDocumentEnd) -> Result<()> + Send + 'static,
    {
        self.data.handlers.document.end.push(Box::new(handler));
        self
    }

    /// Registers a handler that runs once, at the switch to
    /// [pass-through](MemoryLimitAction::PassThrough), inside the
    /// [`write`](StreamingSoup::write) or [`end`](StreamingSoup::end) that reaches the memory
    /// limit. No other handler runs after it.
    ///
    /// It never runs with [`MemoryLimitAction::Fail`]. Several handlers run in registration
    /// order. If one returns an error, the call returns it, nothing is appended, and the stream
    /// is unusable; the input held so far has still reached the output.
    ///
    /// The switch can fall inside a comment, a tag or raw text such as a script, so
    /// [appended](StreamingPassThrough::append) content is not guaranteed to be read as markup,
    /// and a marker such as `<!-- cut -->` can end a comment early and expose its content. To be
    /// certain, use the handler only as a signal and append nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::{
    ///     Arc,
    ///     atomic::{AtomicBool, Ordering},
    /// };
    ///
    /// use scrape_core::{StreamingConfig, StreamingSoup, streaming::MemoryLimitAction};
    ///
    /// let config =
    ///     StreamingConfig::new().max_memory(4096).on_memory_limit(MemoryLimitAction::PassThrough);
    /// let mut streaming = StreamingSoup::with_config(config);
    /// streaming.on_element("a", |el| el.set_attribute("rel", "noopener"))?;
    ///
    /// let incomplete = Arc::new(AtomicBool::new(false));
    /// let flag = Arc::clone(&incomplete);
    /// streaming.on_pass_through(move |_| {
    ///     flag.store(true, Ordering::Relaxed);
    ///     Ok(())
    /// });
    ///
    /// let mut processor = streaming.start();
    /// processor.write(b"<a>1</a><a title='")?;
    /// assert!(!incomplete.load(Ordering::Relaxed));
    /// processor.write("y".repeat(8192).as_bytes())?;
    /// assert!(incomplete.load(Ordering::Relaxed));
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    pub fn on_pass_through<F>(&mut self, handler: F) -> &mut Self
    where
        F: FnOnce(&mut StreamingPassThrough) -> Result<()> + Send + 'static,
    {
        self.data.handlers.pass_through.push(Box::new(handler));
        self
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
        let counters = Counters::default();
        let unbuilt = Unbuilt {
            config,
            handlers,
            counters: counters.clone(),
            sink: Box::new(sink),
            held: Vec::new(),
        };
        StreamingSoup {
            data: ProcessingData {
                stage: Some(Stage::Unbuilt(Box::new(unbuilt))),
                bytes_processed: 0,
                counters,
            },
        }
    }
}

fn verifying_handler(
    verification: Verification,
    start_tags: Arc<Mutex<StartTags>>,
    verdict: Verdict,
    count_open: bool,
) -> ContentHandlers {
    ContentHandlers::default().element(move |el: &mut Element<'_, '_>| {
        let holds = verification.matches(el, &start_tags);
        verdict.current.store(holds, Ordering::Relaxed);
        // Elements without content have no end tag handlers, and no text to count them for.
        if holds
            && count_open
            && let Some(end_tag_handlers) = el.end_tag_handlers()
        {
            verdict.open.fetch_add(1, Ordering::Relaxed);
            let open = Arc::clone(&verdict.open);
            end_tag_handlers.push(Box::new(move |_| {
                open.fetch_sub(1, Ordering::Relaxed);
                Ok(())
            }));
        }
        Ok(())
    })
}

fn element_handler(
    mut handler: super::handlers::ElementFn,
    calls: Arc<AtomicUsize>,
    verdict: Option<Verdict>,
    pending_end_tags: PendingEndTags,
) -> ContentHandlers {
    ContentHandlers::default().element(move |el: &mut Element<'_, '_>| {
        if Verdict::rejects_element(verdict.as_ref()) {
            return Ok(());
        }
        calls.fetch_add(1, Ordering::Relaxed);
        handler(&mut StreamingElement::new(el, &pending_end_tags))?;
        Ok(())
    })
}

fn text_handler(
    mut handler: super::handlers::TextFn,
    text_nodes: Arc<AtomicUsize>,
    verdict: Option<Verdict>,
) -> ContentHandlers {
    ContentHandlers::default().text(move |chunk: &mut TextChunk<'_>| {
        if Verdict::rejects_text(verdict.as_ref()) {
            return Ok(());
        }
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
fn end_tag_handler(
    handler: super::handlers::EndTagFn,
    verdict: Option<Verdict>,
) -> ContentHandlers {
    let handler = Arc::new(Mutex::new(handler));
    ContentHandlers::default().element(move |el: &mut Element<'_, '_>| {
        if Verdict::rejects_element(verdict.as_ref()) {
            return Ok(());
        }
        let element_name = el.tag_name();
        if let Some(end_tag_handlers) = el.end_tag_handlers() {
            let handler = Arc::clone(&handler);
            end_tag_handlers.push(Box::new(move |end_tag| {
                let name = end_tag.name();
                // `lol_html` also runs this on the end tag of an ancestor that closes the element.
                if name == element_name {
                    let mut view = StreamingEndTag::new(name);
                    (handler.lock().unwrap_or_else(PoisonError::into_inner))(&mut view)?;
                    view.apply(end_tag);
                }
                Ok(())
            }));
        }
        Ok(())
    })
}

/// The output of a stream that goes on unchanged after `error` of its rewriter, or why it fails.
fn pass_through_after(
    error: RewritingError,
    bypass: Option<Bypass>,
    max_memory: usize,
) -> Result<SharedSink> {
    match (error, bypass) {
        // The rewriter has already run the hook and flushed what it held to the output.
        (RewritingError::MemoryLimitExceeded(_), Some(Bypass { sink, failure })) => {
            let failure = failure.lock().unwrap_or_else(PoisonError::into_inner).take();
            failure.map_or(Ok(sink), Err)
        }
        (error, _) => Err(rewriting_error(error, max_memory)),
    }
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
    /// Tags and text may be split anywhere between chunks. While the first bytes can still turn
    /// out to be a byte order mark, they are held and no output is produced.
    ///
    /// # Errors
    ///
    /// Returns a handler's error unchanged, [`Error::StreamingMemoryLimit`] if more than
    /// [`StreamingConfig::max_memory`](crate::StreamingConfig::max_memory) bytes are needed and
    /// the stream does not [pass through](MemoryLimitAction::PassThrough),
    /// [`Error::MissingEndTag`] if an end tag closes an edited element that has
    /// [none of its own](StreamingElement#elements-without-an-end-tag), or [`Error::Streaming`]
    /// if the encoding cannot be read or rewriting fails otherwise. The stream is unusable
    /// afterwards: every later call returns [`Error::InvalidStreamingState`].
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
        let stage = self.data.stage.take().ok_or_else(failed_stream)?;
        self.data.bytes_processed += chunk.len();
        self.data.stage = Some(stage.write(chunk)?);
        Ok(())
    }

    /// Whether the memory limit was reached and the input is now copied to the output unchanged,
    /// see [`MemoryLimitAction::PassThrough`].
    ///
    /// From then on no handler runs, so a caller that depends on its handlers can stop feeding
    /// the stream here instead of learning it from [`StreamingStats::passed_through`] after
    /// [`end`](Self::end). [`on_pass_through`](Self::on_pass_through) reports the switch from
    /// inside the call that makes it.
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::{StreamingConfig, StreamingSoup, streaming::MemoryLimitAction};
    ///
    /// let config =
    ///     StreamingConfig::new().max_memory(4096).on_memory_limit(MemoryLimitAction::PassThrough);
    /// let mut streaming = StreamingSoup::with_config(config);
    /// streaming.on_element("a", |_| Ok(()))?;
    /// let mut processor = streaming.start();
    /// assert!(!processor.passed_through());
    ///
    /// processor.write(b"<a title='")?;
    /// processor.write("x".repeat(8192).as_bytes())?;
    /// assert!(processor.passed_through());
    /// # Ok::<(), scrape_core::Error>(())
    /// ```
    #[must_use]
    pub fn passed_through(&self) -> bool {
        matches!(self.data.stage, Some(Stage::PassingThrough(_)))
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
    /// Same as [`write`](Self::write). [`Error::MissingEndTag`] is also returned if the input ends
    /// inside an edited element. Nothing is checked after a switch to
    /// [pass-through](MemoryLimitAction::PassThrough), where
    /// [`passed_through`](StreamingStats::passed_through) is the only sign of an incomplete edit.
    pub fn end(mut self) -> Result<StreamingSoup<state::Finished>> {
        let passed_through = self.data.stage.take().ok_or_else(failed_stream)?.end()?;
        Ok(StreamingSoup {
            data: StreamingStats {
                bytes_processed: self.data.bytes_processed,
                elements_count: self.data.counters.elements.load(Ordering::Relaxed),
                text_nodes_count: self.data.counters.text_nodes.load(Ordering::Relaxed),
                passed_through,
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
    use std::assert_matches;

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
    fn test_decoded_start_tag_is_dropped_when_write_returns() {
        let mut streaming = StreamingSoup::new();
        streaming.on_element(r#"[title="&"]"#, |_| Ok(())).unwrap();
        let mut processor = streaming.start();

        processor.write(br#"<p title="&amp;">"#).unwrap();

        assert_eq!(processor.data.counters.elements.load(Ordering::Relaxed), 1);
        let Some(Stage::Rewriting { start_tags, .. }) = &processor.data.stage else {
            panic!("the stream is rewriting");
        };
        assert!(start_tags.lock().unwrap().is_empty());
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

        let kinds: Vec<&str> = streaming
            .data
            .handlers
            .elements
            .iter()
            .map(|(_, handler)| match handler {
                Handler::Element(_) => "element",
                Handler::Text(_) => "text",
                Handler::EndTag(_) => "end tag",
            })
            .collect();
        assert_eq!(kinds, ["element", "text", "end tag"]);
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

        assert_matches!(feed("a"), Err(Error::StreamingMemoryLimit { max_memory: 65536 }));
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

            assert_matches!(
                result,
                Ok(()) | Err(Error::StreamingMemoryLimit { .. }),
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
        assert!(!stats.passed_through);
    }

    fn rewritten(
        config: StreamingConfig,
        input: &[u8],
        chunk_size: usize,
        register: impl FnOnce(&mut StreamingSoup) -> Result<()>,
    ) -> Result<(Vec<u8>, StreamingStats)> {
        let output = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&output);
        let mut streaming = StreamingSoup::with_config(config);
        register(&mut streaming)?;
        let mut processor =
            streaming.start_with_output(move |bytes| sink.lock().unwrap().extend_from_slice(bytes));
        input.chunks(chunk_size).try_for_each(|chunk| processor.write(chunk))?;
        let stats = processor.end()?.stats().clone();
        let output = output.lock().unwrap().clone();
        Ok((output, stats))
    }

    #[test]
    fn test_pass_through_with_every_handler_kind_keeps_the_input() {
        let input = format!(
            "<!DOCTYPE html><!--c--><ul>{}<li><a title=\"{}\">\u{fc}</a></li></ul>",
            "<li class='a&amp;b'>\u{e9}\u{20ac}\u{1f600}</li>".repeat(8),
            "x".repeat(600),
        );
        for max_memory in [0, 64, 300, 700, 1024, 4096] {
            for chunk_size in 1..=40 {
                let config = StreamingConfig::new()
                    // Without this the preallocated buffer takes a small limit whole.
                    .buffer_size(16)
                    .max_memory(max_memory)
                    .on_memory_limit(MemoryLimitAction::PassThrough);

                let (output, _) = rewritten(config, input.as_bytes(), chunk_size, |streaming| {
                    streaming
                        .on_element("li.a\\&b, a", |_| Ok(()))?
                        .on_text("ul", |_| Ok(()))?
                        .on_end_tag("li", |_| Ok(()))?
                        .on_doctype(|_| Ok(()))
                        .on_comment(|_| Ok(()))
                        .on_document_end(|_| Ok(()));
                    Ok(())
                })
                .unwrap();

                assert_eq!(output, input.as_bytes(), "limit {max_memory}, chunk {chunk_size}");
            }
        }
    }

    #[test]
    fn test_line_breaks_in_values_are_compared_decoded() {
        let ids = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&ids);
        let html = b"<p id=1 title='a\r\nb'></p><p id=2 title='a&#13;b'></p><P ID=3 TITLE='a\rb'>";

        rewritten(StreamingConfig::new(), html, 7, |streaming| {
            streaming.on_element("p[title='a\\a b']", move |el| {
                sink.lock().unwrap().push(el.get_attribute("id"));
                Ok(())
            })?;
            Ok(())
        })
        .unwrap();

        assert_eq!(*ids.lock().unwrap(), [Some("1".to_owned()), Some("3".to_owned())]);
    }

    #[test]
    fn test_passed_through_is_visible_from_the_write_that_reaches_the_limit() {
        let config = StreamingConfig::new()
            .max_memory(16 * 1024)
            .on_memory_limit(MemoryLimitAction::PassThrough);
        let mut streaming = StreamingSoup::with_config(config);
        streaming.on_element("a", |_| Ok(())).unwrap();
        let mut processor = streaming.start();

        processor.write(b"<p></p>").unwrap();
        assert!(!processor.passed_through());

        processor.write(format!("<a title='{}", "x".repeat(32 * 1024)).as_bytes()).unwrap();
        assert!(processor.passed_through());

        processor.write(b"'></a>").unwrap();
        assert!(processor.passed_through());
        assert!(processor.end().unwrap().stats().passed_through);
    }

    #[test]
    fn test_encoding_error_from_end_without_a_write() {
        let processor =
            StreamingSoup::with_config(StreamingConfig::new().encoding("utf-16le")).start();

        assert_matches!(processor.end().map(drop), Err(Error::Streaming(_)));
    }

    #[test]
    fn test_byte_order_mark_prefixes() {
        for head in [&b""[..], b"\xef", b"\xef\xbb", b"\xff", b"\xfe"] {
            assert!(may_become_byte_order_mark(head), "{head:?}");
        }
        for head in [&b"<"[..], b"\xef\xbb\xbf", b"\xff\xfe", b"\xfe\xff", b"\xef<"] {
            assert!(!may_become_byte_order_mark(head), "{head:?}");
        }
    }
}
