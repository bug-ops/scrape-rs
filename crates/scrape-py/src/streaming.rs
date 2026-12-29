//! Chunked parsing and rewriting with Python handlers.
//!
//! The core runs its handlers while a chunk is written. A handler edits an owned copy of what it
//! was called for, which is applied when it returns. The interpreter stays attached during
//! `write`, because re-attaching for every handler call would stall on other Python threads.

use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicBool, Ordering},
};

use pyo3::{
    PyTraverseError, PyVisit,
    exceptions::{PyRuntimeError, PyTypeError},
    intern,
    prelude::*,
};
use scrape_core::{
    ContentType, DetachedElement, MemoryLimitAction, SlotRefusal, StreamSlot, StreamingComment,
    StreamingConfig, StreamingDoctype, StreamingDocumentEnd, StreamingEndTag, StreamingPassThrough,
    StreamingSoup, streaming::state::Processing,
};

use crate::error::IntoPyErr;

/// The exception a handler raised, carried past the core, which keeps only a message.
type Raised = Arc<Mutex<Option<PyErr>>>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn raise(raised: &Raised, error: PyErr) -> scrape_core::Error {
    *lock(raised) = Some(error);
    scrape_core::Error::handler_error("a Python handler raised")
}

/// Refuses a coroutine or another awaitable returned by a handler: the edits are applied when the
/// handler returns, and nothing would await it before.
fn refuse_awaitable(returned: &Bound<'_, PyAny>) -> PyResult<()> {
    let py = returned.py();
    if !returned.hasattr(intern!(py, "__await__"))? {
        return Ok(());
    }
    // Closed, so that Python does not also warn that it was never awaited.
    if let Ok(close) = returned.getattr(intern!(py, "close")) {
        close.call0()?;
    }
    Err(PyTypeError::new_err("handler returned an awaitable; handlers must be synchronous"))
}

fn callable(handler: Bound<'_, PyAny>) -> PyResult<Arc<Py<PyAny>>> {
    if !handler.is_callable() {
        return Err(PyTypeError::new_err("handler: callable expected"));
    }
    Ok(Arc::new(handler.unbind()))
}

fn refused(refusal: SlotRefusal) -> PyErr {
    PyRuntimeError::new_err(refusal.to_string())
}

/// Calls a handler with one argument, keeping what it raised for the `write` or `end` call.
fn call_handler<A>(handler: &Py<PyAny>, argument: A, raised: &Raised) -> scrape_core::Result<()>
where
    A: for<'py> IntoPyObject<'py>,
{
    Python::attach(|py| {
        handler.call1(py, (argument,)).and_then(|value| refuse_awaitable(value.bind(py)))
    })
    .map_err(|error| raise(raised, error))
}

/// A value lent to a handler, taken back when the handler returns.
type Lent<T> = Arc<Mutex<Option<T>>>;

/// Calls a handler with a wrapper of `value` and returns the value with the edits of the handler.
/// The wrapper cannot be used afterwards, also if the handler raised.
fn lend<T, W>(
    value: T,
    wrap: impl FnOnce(Lent<T>) -> W,
    handler: &Py<PyAny>,
    raised: &Raised,
) -> scrape_core::Result<Option<T>>
where
    W: for<'py> IntoPyObject<'py>,
{
    let lent = Arc::new(Mutex::new(Some(value)));
    let outcome = call_handler(handler, wrap(Arc::clone(&lent)), raised);
    let value = lock(&lent).take();
    outcome.map(|()| value)
}

fn with_lent<T, R>(
    lent: &Mutex<Option<T>>,
    name: &str,
    operate: impl FnOnce(&mut T) -> R,
) -> PyResult<R> {
    lock(lent).as_mut().map(operate).ok_or_else(|| {
        PyRuntimeError::new_err(format!("the {name} can only be used inside its handler"))
    })
}

const fn content_type(html: bool) -> ContentType {
    if html { ContentType::Html } else { ContentType::Text }
}

/// Parses and rewrites HTML chunk by chunk without building a document.
///
/// Register the handlers, write the chunks, then call `end`. The bytes that `write` and `end`
/// return, put together, are the rewritten document. An exception of a handler ends the stream,
/// and `write` or `end` raises it.
///
/// Selectors are matched from the start tag alone, so combinators and pseudo-classes that
/// depend on other elements, such as `:first-child`, are rejected. Character references in
/// attribute values are decoded before the comparison. Text arrives undecoded.
///
/// Example:
///     >>> stream = StreamingSoup()
///     >>> stream.on_element("a[href]", lambda el: el.set_attribute("rel", "noopener"))
///     >>> out = stream.write(b"<a href='/'>x</a>") + stream.end()
#[pyclass(name = "StreamingSoup", frozen)]
pub struct PyStreamingSoup {
    slot: Mutex<StreamSlot>,
    /// Shares each handler with the rewriter, for the garbage collector.
    handlers: Mutex<Vec<Arc<Py<PyAny>>>>,
    output: Arc<Mutex<Vec<u8>>>,
    raised: Raised,
    passed_through: AtomicBool,
}

#[pymethods]
impl PyStreamingSoup {
    /// Create a stream.
    ///
    /// Args:
    ///     max_memory: Limit of the memory the parser holds, in bytes. A limit below
    ///         about 4 KiB can be too small even for a short document.
    ///     encoding: Label of the encoding of the input, such as the charset of a
    ///         Content-Type header. A byte order mark wins over it, and it wins over
    ///         a `meta` declaration. A label that names no encoding is ignored.
    ///     pass_through_on_memory_limit: At the memory limit, copy the rest of the
    ///         input to the output unchanged instead of failing. No handler runs on
    ///         the rest except `on_pass_through`, so do not use it with handlers that
    ///         remove unsafe content.
    #[new]
    #[pyo3(
        signature = (
            *,
            max_memory = StreamingConfig::default().max_memory,
            encoding = None,
            pass_through_on_memory_limit = false
        ),
        text_signature = "(*, max_memory=67108864, encoding=None, pass_through_on_memory_limit=False)"
    )]
    fn new(max_memory: usize, encoding: Option<&str>, pass_through_on_memory_limit: bool) -> Self {
        let mut config = StreamingConfig::new().max_memory(max_memory);
        if let Some(label) = encoding {
            config = config.encoding(label);
        }
        if pass_through_on_memory_limit {
            config = config.on_memory_limit(MemoryLimitAction::PassThrough);
        }
        Self {
            slot: Mutex::new(StreamSlot::new(StreamingSoup::with_config(config))),
            handlers: Mutex::default(),
            output: Arc::default(),
            raised: Arc::default(),
            passed_through: AtomicBool::new(false),
        }
    }

    /// Whether the memory limit was reached and input is copied to the output
    /// unchanged. Inside a handler, the value from before the current call.
    #[getter]
    fn passed_through(&self) -> bool {
        self.passed_through.load(Ordering::Relaxed)
    }

    /// Call `handler` for every element that matches the selector.
    ///
    /// The handler must be synchronous: an awaitable it returns raises TypeError from
    /// `write` or `end`.
    ///
    /// Args:
    ///     selector: CSS selector, matched from the start tag alone; combinators and
    ///         pseudo-classes that depend on other elements, such as `:first-child`,
    ///         are rejected.
    ///     handler: Called with a StreamingElement, which can be used only until
    ///         the handler returns.
    ///
    /// Raises:
    ///     ValueError: If the selector is rejected.
    ///     TypeError: If the handler is not callable.
    ///     RuntimeError: If a chunk has been written already.
    fn on_element(&self, selector: &str, handler: Bound<'_, PyAny>) -> PyResult<()> {
        let handler = callable(handler)?;
        let shared = Arc::clone(&handler);
        let raised = Arc::clone(&self.raised);
        self.register(handler, |soup| {
            soup.on_element(selector, move |element| {
                let wrap = |detached| PyStreamingElement { detached };
                let detached = lend(element.detach(), wrap, &shared, &raised)?;
                detached.map_or(Ok(()), |detached| element.apply(detached))
            })
            .map(drop)
        })
    }

    /// Call `handler` with the text inside elements that match the selector.
    ///
    /// The handler must be synchronous, as for `on_element`.
    ///
    /// Args:
    ///     selector: CSS selector.
    ///     handler: Called with each piece of text as written in the source; one
    ///         text node may arrive in several pieces.
    ///
    /// Raises:
    ///     ValueError: If the selector is rejected.
    ///     TypeError: If the handler is not callable.
    ///     RuntimeError: If a chunk has been written already.
    fn on_text(&self, selector: &str, handler: Bound<'_, PyAny>) -> PyResult<()> {
        let handler = callable(handler)?;
        let shared = Arc::clone(&handler);
        let raised = Arc::clone(&self.raised);
        self.register(handler, |soup| {
            soup.on_text(selector, move |text| call_handler(&shared, text, &raised)).map(drop)
        })
    }

    /// Call `handler` at the end tag of every element that matches the selector.
    ///
    /// Void and implicitly closed elements have no end tag. The handler must be
    /// synchronous, as for `on_element`.
    ///
    /// Args:
    ///     selector: CSS selector, as for `on_element`.
    ///     handler: Called with a StreamingEndTag, which can be used only until
    ///         the handler returns.
    ///
    /// Raises:
    ///     ValueError: If the selector is rejected.
    ///     TypeError: If the handler is not callable.
    ///     RuntimeError: If a chunk has been written already.
    fn on_end_tag(&self, selector: &str, handler: Bound<'_, PyAny>) -> PyResult<()> {
        let handler = callable(handler)?;
        let shared = Arc::clone(&handler);
        let raised = Arc::clone(&self.raised);
        self.register(handler, |soup| {
            soup.on_end_tag(selector, move |end_tag| {
                let wrap = |view| PyStreamingEndTag { view };
                if let Some(edited) = lend(end_tag.clone(), wrap, &shared, &raised)? {
                    *end_tag = edited;
                }
                Ok(())
            })
            .map(drop)
        })
    }

    /// Call `handler` once, when the memory limit makes the stream pass through.
    ///
    /// It runs inside the `write` or `end` that reaches the limit, only with
    /// `pass_through_on_memory_limit`. The switch can fall inside a comment, a tag
    /// or raw text such as a script, so appended content is not guaranteed to be
    /// read as markup, and a marker such as `<!-- cut -->` can end a comment early
    /// and expose its content. To be certain, use the handler only as a signal and
    /// append nothing.
    ///
    /// Args:
    ///     handler: Called with a StreamingPassThrough, which can be used only
    ///         until the handler returns; it must be synchronous.
    ///
    /// Raises:
    ///     TypeError: If the handler is not callable.
    ///     RuntimeError: If a chunk has been written already.
    fn on_pass_through(&self, handler: Bound<'_, PyAny>) -> PyResult<()> {
        let handler = callable(handler)?;
        let shared = Arc::clone(&handler);
        let raised = Arc::clone(&self.raised);
        self.register(handler, |soup| {
            soup.on_pass_through(move |switch| {
                let wrap = |view| PyStreamingPassThrough { view };
                if let Some(edited) = lend(switch.clone(), wrap, &shared, &raised)? {
                    *switch = edited;
                }
                Ok(())
            });
            Ok(())
        })
    }

    /// Call `handler` for the doctype declaration.
    ///
    /// Args:
    ///     handler: Called with a StreamingDoctype; it must be synchronous.
    ///
    /// Raises:
    ///     TypeError: If the handler is not callable.
    ///     RuntimeError: If a chunk has been written already.
    fn on_doctype(&self, handler: Bound<'_, PyAny>) -> PyResult<()> {
        let handler = callable(handler)?;
        let shared = Arc::clone(&handler);
        let raised = Arc::clone(&self.raised);
        self.register(handler, |soup| {
            soup.on_doctype(move |doctype| {
                call_handler(&shared, PyStreamingDoctype(doctype.clone()), &raised)
            });
            Ok(())
        })
    }

    /// Call `handler` for every comment of the document.
    ///
    /// Args:
    ///     handler: Called with a StreamingComment, which can be used only until
    ///         the handler returns; it must be synchronous.
    ///
    /// Raises:
    ///     TypeError: If the handler is not callable.
    ///     RuntimeError: If a chunk has been written already.
    fn on_comment(&self, handler: Bound<'_, PyAny>) -> PyResult<()> {
        let handler = callable(handler)?;
        let shared = Arc::clone(&handler);
        let raised = Arc::clone(&self.raised);
        self.register(handler, |soup| {
            soup.on_comment(move |comment| {
                let wrap = |view| PyStreamingComment { view };
                if let Some(edited) = lend(comment.clone(), wrap, &shared, &raised)? {
                    *comment = edited;
                }
                Ok(())
            });
            Ok(())
        })
    }

    /// Call `handler` once, inside `end`, where content can be appended.
    ///
    /// It does not run if the stream passed the input through.
    ///
    /// Args:
    ///     handler: Called with a StreamingDocumentEnd, which can be used only
    ///         until the handler returns; it must be synchronous.
    ///
    /// Raises:
    ///     TypeError: If the handler is not callable.
    ///     RuntimeError: If a chunk has been written already.
    fn on_document_end(&self, handler: Bound<'_, PyAny>) -> PyResult<()> {
        let handler = callable(handler)?;
        let shared = Arc::clone(&handler);
        let raised = Arc::clone(&self.raised);
        self.register(handler, |soup| {
            soup.on_document_end(move |end| {
                let wrap = |view| PyStreamingDocumentEnd { view };
                if let Some(edited) = lend(end.clone(), wrap, &shared, &raised)? {
                    *end = edited;
                }
                Ok(())
            });
            Ok(())
        })
    }

    /// Process a chunk of the document. Tags and text may be split anywhere between chunks.
    ///
    /// Args:
    ///     chunk: Bytes of the document.
    ///
    /// Returns:
    ///     The rewritten output that is available so far.
    ///
    /// Raises:
    ///     RuntimeError: If the memory limit is exceeded or the stream cannot be
    ///         used. An exception of a handler propagates unchanged. The stream is
    ///         unusable after a failure.
    fn write(&self, chunk: &[u8]) -> PyResult<Vec<u8>> {
        let mut processor = self.take_processor()?;
        match processor.write(chunk) {
            Ok(()) => {
                self.passed_through.store(processor.passed_through(), Ordering::Relaxed);
                // Dropped outside the lock, as in `close`.
                let previous = lock(&self.slot).restore(processor);
                drop(previous);
                Ok(std::mem::take(&mut *lock(&self.output)))
            }
            Err(error) => Err(self.fail(error)),
        }
    }

    /// Process the rest of the input and close the stream.
    ///
    /// Returns:
    ///     The rest of the rewritten output.
    ///
    /// Raises:
    ///     As `write`.
    fn end(&self) -> PyResult<Vec<u8>> {
        let processor = self.take_processor()?;
        match processor.end() {
            Ok(finished) => {
                self.passed_through.store(finished.stats().passed_through, Ordering::Relaxed);
                self.close(StreamSlot::finish);
                Ok(std::mem::take(&mut *lock(&self.output)))
            }
            Err(error) => Err(self.fail(error)),
        }
    }

    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        if let Ok(handlers) = self.handlers.try_lock() {
            for handler in handlers.iter() {
                visit.call(&**handler)?;
            }
        }
        Ok(())
    }

    fn __clear__(&self) {
        self.close(StreamSlot::fail);
    }
}

impl PyStreamingSoup {
    fn register(
        &self,
        handler: Arc<Py<PyAny>>,
        add: impl FnOnce(&mut StreamingSoup) -> scrape_core::Result<()>,
    ) -> PyResult<()> {
        lock(&self.slot).register(add).map_err(refused)?.map_err(IntoPyErr::into_py_err)?;
        lock(&self.handlers).push(handler);
        Ok(())
    }

    /// Takes the parser out for one call, starting it on the first one.
    fn take_processor(&self) -> PyResult<StreamingSoup<Processing>> {
        let output = Arc::clone(&self.output);
        lock(&self.slot)
            .take(|soup| {
                soup.start_with_output(move |bytes| lock(&output).extend_from_slice(bytes))
            })
            .map_err(refused)
    }

    /// Releases the parser and the handlers.
    fn close(&self, settle: fn(&mut StreamSlot) -> StreamSlot) {
        // Dropped outside the lock, because releasing a handler can run Python code.
        let previous = settle(&mut lock(&self.slot));
        let handlers = std::mem::take(&mut *lock(&self.handlers));
        drop((previous, handlers));
    }

    fn fail(&self, error: scrape_core::Error) -> PyErr {
        self.close(StreamSlot::fail);
        lock(&self.raised).take().unwrap_or_else(|| error.into_py_err())
    }
}

/// The element a handler of `StreamingSoup.on_element` receives.
///
/// Its edits are applied when the handler returns; reads reflect earlier edits. Every method
/// raises RuntimeError once the handler has returned.
///
/// # Elements without an end tag
///
/// The stream does not infer optional end tags. A non-void element written without its own, such
/// as `<p>x` or an `<li>` followed by the next one, stays open until the end tag of an enclosing
/// element closes it or the input ends. Everything up to there counts as its content, so
/// `set_inner_content`, `replace` and `remove` drop the following siblings too.
///
/// Nothing tells the caller that this happened, and edits of the end of the element behave as
/// follows:
///
/// - at the end of the input, `append` and `after` content is lost;
/// - at an enclosing end tag, `append` content is written before that tag and `after` content
///   behind it, and `replace`, `remove` and `remove_and_keep_content` delete that tag;
/// - one end tag makes these changes for one element only: the outermost one it closes, its own
///   element included, that was edited with `append`, `after`, `replace`, `remove` or
///   `remove_and_keep_content`. Those of the elements inside it are dropped. Other edits of an
///   outer element, such as `set_attribute`, `prepend` or `set_inner_content`, do not count.
///
/// `before` and `prepend` are not affected. Void elements such as `<br>` and
/// `<img>` have no content, so none of this applies to them.
#[pyclass(name = "StreamingElement", frozen)]
pub struct PyStreamingElement {
    detached: Lent<DetachedElement>,
}

impl PyStreamingElement {
    fn with<T>(&self, operate: impl FnOnce(&mut DetachedElement) -> T) -> PyResult<T> {
        with_lent(&self.detached, "element", operate)
    }

    fn insert(
        &self,
        content: &str,
        html: bool,
        place: fn(&mut DetachedElement, &str, ContentType),
    ) -> PyResult<()> {
        self.with(|element| place(element, content, content_type(html)))
    }
}

#[pymethods]
impl PyStreamingElement {
    /// Get the tag name.
    fn tag_name(&self) -> PyResult<String> {
        self.with(|element| element.tag_name())
    }

    /// Check if the element has an attribute.
    fn has_attribute(&self, name: &str) -> PyResult<bool> {
        self.with(|element| element.has_attribute(name))
    }

    /// Get an attribute value with character references decoded, or None.
    fn get_attribute(&self, name: &str) -> PyResult<Option<String>> {
        self.with(|element| element.get_attribute(name))
    }

    /// Get all attributes as (name, value) pairs.
    fn attributes(&self) -> PyResult<Vec<(String, String)>> {
        self.with(|element| element.attributes().collect())
    }

    /// Set an attribute; the value is plain text and is escaped in the output.
    ///
    /// Raises:
    ///     ValueError: If the attribute name is invalid.
    fn set_attribute(&self, name: &str, value: &str) -> PyResult<()> {
        self.with(|element| element.set_attribute(name, value))?.map_err(IntoPyErr::into_py_err)
    }

    /// Remove an attribute, if it exists.
    fn remove_attribute(&self, name: &str) -> PyResult<()> {
        self.with(|element| element.remove_attribute(name))
    }

    /// Insert content before the element, escaped unless `html` is true.
    #[pyo3(signature = (content, *, html=false))]
    fn before(&self, content: &str, html: bool) -> PyResult<()> {
        self.insert(content, html, DetachedElement::before)
    }

    /// Insert content after the element, escaped unless `html` is true.
    ///
    /// See the class notes on elements without an end tag.
    #[pyo3(signature = (content, *, html=false))]
    fn after(&self, content: &str, html: bool) -> PyResult<()> {
        self.insert(content, html, DetachedElement::after)
    }

    /// Insert content as the first child, escaped unless `html` is true.
    #[pyo3(signature = (content, *, html=false))]
    fn prepend(&self, content: &str, html: bool) -> PyResult<()> {
        self.insert(content, html, DetachedElement::prepend)
    }

    /// Insert content as the last child, escaped unless `html` is true.
    ///
    /// See the class notes on elements without an end tag.
    #[pyo3(signature = (content, *, html=false))]
    fn append(&self, content: &str, html: bool) -> PyResult<()> {
        self.insert(content, html, DetachedElement::append)
    }

    /// Replace the children, escaping the content unless `html` is true.
    ///
    /// See the class notes on elements without an end tag.
    #[pyo3(signature = (content, *, html=false))]
    fn set_inner_content(&self, content: &str, html: bool) -> PyResult<()> {
        self.insert(content, html, DetachedElement::set_inner_content)
    }

    /// Replace the element, escaping the content unless `html` is true.
    ///
    /// See the class notes on elements without an end tag.
    #[pyo3(signature = (content, *, html=false))]
    fn replace(&self, content: &str, html: bool) -> PyResult<()> {
        self.insert(content, html, DetachedElement::replace)
    }

    /// Remove the element and its content.
    ///
    /// See the class notes on elements without an end tag.
    fn remove(&self) -> PyResult<()> {
        self.with(DetachedElement::remove)
    }

    /// Remove the element but keep its content.
    ///
    /// See the class notes on elements without an end tag.
    fn remove_and_keep_content(&self) -> PyResult<()> {
        self.with(DetachedElement::remove_and_keep_content)
    }
}

/// The doctype declaration a handler of `StreamingSoup.on_doctype` receives.
#[pyclass(name = "StreamingDoctype", frozen)]
pub struct PyStreamingDoctype(StreamingDoctype);

#[pymethods]
impl PyStreamingDoctype {
    /// Get the name, lowercased, or None.
    fn name(&self) -> Option<&str> {
        self.0.name()
    }

    /// Get the public identifier, or None.
    fn public_id(&self) -> Option<&str> {
        self.0.public_id()
    }

    /// Get the system identifier, or None.
    fn system_id(&self) -> Option<&str> {
        self.0.system_id()
    }
}

/// The comment a handler of `StreamingSoup.on_comment` receives.
///
/// Its edits are applied when the handler returns. Every method raises RuntimeError once the
/// handler has returned.
#[pyclass(name = "StreamingComment", frozen)]
pub struct PyStreamingComment {
    view: Lent<StreamingComment>,
}

impl PyStreamingComment {
    fn with<T>(&self, operate: impl FnOnce(&mut StreamingComment) -> T) -> PyResult<T> {
        with_lent(&self.view, "comment", operate)
    }
}

#[pymethods]
impl PyStreamingComment {
    /// Get the text between `<!--` and `-->`, as written in the source.
    fn text(&self) -> PyResult<String> {
        self.with(|comment| comment.text().to_owned())
    }

    /// Remove the comment from the output.
    fn remove(&self) -> PyResult<()> {
        self.with(StreamingComment::remove)
    }

    /// Replace the whole comment, escaping the content unless `html` is true.
    #[pyo3(signature = (content, *, html=false))]
    fn replace(&self, content: &str, html: bool) -> PyResult<()> {
        self.with(|comment| comment.replace(content, content_type(html)))
    }
}

/// The end of the document, as a handler of `StreamingSoup.on_document_end` receives it.
///
/// Every method raises RuntimeError once the handler has returned.
#[pyclass(name = "StreamingDocumentEnd", frozen)]
pub struct PyStreamingDocumentEnd {
    view: Lent<StreamingDocumentEnd>,
}

#[pymethods]
impl PyStreamingDocumentEnd {
    /// Append content after everything the input produced, escaped unless `html` is true.
    #[pyo3(signature = (content, *, html=false))]
    fn append(&self, content: &str, html: bool) -> PyResult<()> {
        with_lent(&self.view, "document end", |end| end.append(content, content_type(html)))
    }
}

/// The end tag a handler of `StreamingSoup.on_end_tag` receives.
///
/// Its edits are applied when the handler returns. Every method raises RuntimeError once the
/// handler has returned.
#[pyclass(name = "StreamingEndTag", frozen)]
pub struct PyStreamingEndTag {
    view: Lent<StreamingEndTag>,
}

impl PyStreamingEndTag {
    fn with<T>(&self, operate: impl FnOnce(&mut StreamingEndTag) -> T) -> PyResult<T> {
        with_lent(&self.view, "end tag", operate)
    }
}

#[pymethods]
impl PyStreamingEndTag {
    /// Get the tag name, lowercased.
    fn tag_name(&self) -> PyResult<String> {
        self.with(|end_tag| end_tag.tag_name().to_owned())
    }

    /// Insert content before the end tag, escaped unless `html` is true.
    #[pyo3(signature = (content, *, html=false))]
    fn before(&self, content: &str, html: bool) -> PyResult<()> {
        self.with(|end_tag| end_tag.before(content, content_type(html)))
    }

    /// Insert content after the end tag, escaped unless `html` is true.
    #[pyo3(signature = (content, *, html=false))]
    fn after(&self, content: &str, html: bool) -> PyResult<()> {
        self.with(|end_tag| end_tag.after(content, content_type(html)))
    }
}

/// The switch to pass-through, as a handler of `StreamingSoup.on_pass_through` receives it.
///
/// Every method raises RuntimeError once the handler has returned.
#[pyclass(name = "StreamingPassThrough", frozen)]
pub struct PyStreamingPassThrough {
    view: Lent<StreamingPassThrough>,
}

#[pymethods]
impl PyStreamingPassThrough {
    /// Write content before the first unchanged byte, escaped unless `html` is true.
    ///
    /// The switch can fall inside a comment, a tag or raw text such as a script, so
    /// appended content is not guaranteed to be read as markup, and a marker such as
    /// `<!-- cut -->` can end a comment early and expose its content. To be certain,
    /// use the handler only as a signal and append nothing.
    ///
    /// Never append untrusted data: escaping does not make it safe there, and inside a
    /// script even escaped text runs as code.
    #[pyo3(signature = (content, *, html=false))]
    fn append(&self, content: &str, html: bool) -> PyResult<()> {
        with_lent(&self.view, "pass-through", |switch| {
            switch.append(content, content_type(html));
        })
    }
}
