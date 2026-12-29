//! Chunked parsing and rewriting with Python handlers.
//!
//! The core runs its handlers while a chunk is written. A handler edits an owned copy of the
//! element, which is applied when it returns. The interpreter stays attached during `write`,
//! because re-attaching for every handler call would stall on other Python threads.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use pyo3::{
    PyTraverseError, PyVisit,
    exceptions::{PyRuntimeError, PyTypeError},
    intern,
    prelude::*,
};
use scrape_core::{
    ContentType, DetachedElement, StreamingConfig, StreamingSoup, streaming::state::Processing,
};

use crate::error::IntoPyErr;

/// The exception a handler raised, carried past the core, which keeps only a message.
type Raised = Arc<Mutex<Option<PyErr>>>;

/// Where the core parser is. It is taken out for every `write` and `end`, so that a handler which
/// calls back into the stream gets an error.
enum Slot {
    Idle(Box<StreamingSoup>),
    Running(Box<StreamingSoup<Processing>>),
    Busy,
    Ended,
    Failed,
}

impl Slot {
    const fn refusal(&self) -> &'static str {
        match self {
            Self::Idle(_) | Self::Running(_) => {
                "handlers must be registered before the first write"
            }
            Self::Busy => "the stream cannot be used while it processes a chunk",
            Self::Ended => "the stream has ended",
            Self::Failed => "the stream failed on an earlier call",
        }
    }
}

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

/// Parses and rewrites HTML chunk by chunk without building a document.
///
/// Register the handlers, write the chunks, then call `end`. The bytes that `write` and `end`
/// return, put together, are the rewritten document. An exception of a handler ends the stream,
/// and `write` or `end` raises it.
///
/// Attribute selectors compare values as written in the source, and text arrives undecoded.
///
/// Example:
///     >>> stream = StreamingSoup()
///     >>> stream.on_element("a[href]", lambda el: el.set_attribute("rel", "noopener"))
///     >>> out = stream.write(b"<a href='/'>x</a>") + stream.end()
#[pyclass(name = "StreamingSoup", frozen)]
pub struct PyStreamingSoup {
    slot: Mutex<Slot>,
    /// Shares each handler with the rewriter, for the garbage collector.
    handlers: Mutex<Vec<Arc<Py<PyAny>>>>,
    output: Arc<Mutex<Vec<u8>>>,
    raised: Raised,
}

#[pymethods]
impl PyStreamingSoup {
    /// Create a stream.
    ///
    /// Args:
    ///     max_memory: Limit of the memory the parser holds, in bytes.
    #[new]
    #[pyo3(
        signature = (*, max_memory = StreamingConfig::default().max_memory),
        text_signature = "(*, max_memory=67108864)"
    )]
    fn new(max_memory: usize) -> Self {
        let config = StreamingConfig::new().max_memory(max_memory);
        Self {
            slot: Mutex::new(Slot::Idle(Box::new(StreamingSoup::with_config(config)))),
            handlers: Mutex::default(),
            output: Arc::default(),
            raised: Arc::default(),
        }
    }

    /// Call `handler` for every element that matches the selector.
    ///
    /// The handler must be synchronous: an awaitable it returns raises TypeError from
    /// `write` or `end`.
    ///
    /// Args:
    ///     selector: CSS selector; sibling combinators and pseudo-classes that need
    ///         later input, such as `:last-child`, are rejected.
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
                let detached = Arc::new(Mutex::new(Some(element.detach())));
                let outcome = Python::attach(|py| {
                    let handle = PyStreamingElement { detached: Arc::clone(&detached) };
                    shared.call1(py, (handle,)).and_then(|value| refuse_awaitable(value.bind(py)))
                });
                // Taken even after an exception, so that a kept element cannot be used.
                let detached = lock(&detached).take();
                outcome.map_err(|error| raise(&raised, error))?;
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
            soup.on_text(selector, move |text| {
                Python::attach(|py| {
                    shared.call1(py, (text,)).and_then(|value| refuse_awaitable(value.bind(py)))
                })
                .map_err(|error| raise(&raised, error))
            })
            .map(drop)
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
                *lock(&self.slot) = Slot::Running(processor);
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
            Ok(_) => {
                self.close(Slot::Ended);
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
        self.close(Slot::Failed);
    }
}

impl PyStreamingSoup {
    fn register(
        &self,
        handler: Arc<Py<PyAny>>,
        add: impl FnOnce(&mut StreamingSoup) -> scrape_core::Result<()>,
    ) -> PyResult<()> {
        match &mut *lock(&self.slot) {
            Slot::Idle(soup) => add(soup).map_err(IntoPyErr::into_py_err)?,
            other => return Err(PyRuntimeError::new_err(other.refusal())),
        }
        lock(&self.handlers).push(handler);
        Ok(())
    }

    /// Takes the parser out for one call, starting it on the first one.
    fn take_processor(&self) -> PyResult<Box<StreamingSoup<Processing>>> {
        let mut slot = lock(&self.slot);
        let processor = match std::mem::replace(&mut *slot, Slot::Busy) {
            Slot::Idle(soup) => {
                let output = Arc::clone(&self.output);
                Ok(Box::new(soup.start_with_output(move |bytes| {
                    lock(&output).extend_from_slice(bytes);
                })))
            }
            Slot::Running(processor) => Ok(processor),
            other => {
                let error = PyRuntimeError::new_err(other.refusal());
                *slot = other;
                Err(error)
            }
        };
        drop(slot);
        processor
    }

    /// Releases the parser and the handlers.
    fn close(&self, state: Slot) {
        // Dropped outside the lock, because releasing a handler can run Python code.
        let previous = std::mem::replace(&mut *lock(&self.slot), state);
        let handlers = std::mem::take(&mut *lock(&self.handlers));
        drop((previous, handlers));
    }

    fn fail(&self, error: scrape_core::Error) -> PyErr {
        self.close(Slot::Failed);
        lock(&self.raised).take().unwrap_or_else(|| error.into_py_err())
    }
}

/// The element a handler of `StreamingSoup.on_element` receives.
///
/// Its edits are applied when the handler returns; reads reflect earlier edits. Every method
/// raises RuntimeError once the handler has returned.
#[pyclass(name = "StreamingElement", frozen)]
pub struct PyStreamingElement {
    detached: Arc<Mutex<Option<DetachedElement>>>,
}

impl PyStreamingElement {
    fn with<T>(&self, operate: impl FnOnce(&mut DetachedElement) -> T) -> PyResult<T> {
        lock(&self.detached).as_mut().map(operate).ok_or_else(|| {
            PyRuntimeError::new_err("the element can only be used inside its handler")
        })
    }

    fn insert(
        &self,
        content: &str,
        html: bool,
        place: fn(&mut DetachedElement, &str, ContentType),
    ) -> PyResult<()> {
        let content_type = if html { ContentType::Html } else { ContentType::Text };
        self.with(|element| place(element, content, content_type))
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
    #[pyo3(signature = (content, *, html=false))]
    fn append(&self, content: &str, html: bool) -> PyResult<()> {
        self.insert(content, html, DetachedElement::append)
    }

    /// Replace the children, escaping the content unless `html` is true.
    #[pyo3(signature = (content, *, html=false))]
    fn set_inner_content(&self, content: &str, html: bool) -> PyResult<()> {
        self.insert(content, html, DetachedElement::set_inner_content)
    }

    /// Replace the element, escaping the content unless `html` is true.
    #[pyo3(signature = (content, *, html=false))]
    fn replace(&self, content: &str, html: bool) -> PyResult<()> {
        self.insert(content, html, DetachedElement::replace)
    }

    /// Remove the element and its content.
    fn remove(&self) -> PyResult<()> {
        self.with(DetachedElement::remove)
    }

    /// Remove the element but keep its content.
    fn remove_and_keep_content(&self) -> PyResult<()> {
        self.with(DetachedElement::remove_and_keep_content)
    }
}
