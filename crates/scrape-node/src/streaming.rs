//! Chunked parsing and rewriting with JavaScript handlers.
//!
//! The core runs its handlers while a chunk is written, so a handler gets its `Env` from the
//! `write` or `end` call that is on the stack, and edits an owned copy of the element that is
//! applied when the handler returns.
//!
//! The JavaScript stream object is the only strong holder of its handlers, and Rust reads them
//! through `WeakRef`. A strong reference from Rust would be a root of the garbage collector, and a
//! handler that refers to its stream would keep an abandoned stream alive.

#![expect(clippy::needless_pass_by_value, reason = "napi extracts arguments by value")]

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
};

use napi::bindgen_prelude::*;
use napi_derive::napi;
use scrape_core::{
    ContentType, DetachedElement, StreamingConfig, StreamingSoup as CoreStreamingSoup,
    streaming::state::Processing,
};

use crate::{
    config::{checked_u32, options_from_arg},
    error::IntoNapiError,
};

thread_local! {
    static CALL_ENV: Cell<Option<Env>> = const { Cell::new(None) };
}

/// Makes `env` available to the handlers until dropped. Nested calls restore the outer value.
struct EnvScope(Option<Env>);

impl EnvScope {
    fn enter(env: Env) -> Self {
        Self(CALL_ENV.replace(Some(env)))
    }
}

impl Drop for EnvScope {
    fn drop(&mut self) {
        CALL_ENV.set(self.0);
    }
}

/// What a handler threw, carried past the core, which keeps only a message.
type Raised = Arc<Mutex<Option<Error>>>;

/// Returns the handler of a `WeakRef`; the reference itself keeps only the `WeakRef` alive.
type WeakHandler = FunctionRef<(), Unknown<'static>>;

fn call_handler<A: ToNapiValue + 'static>(
    handler: &WeakHandler,
    argument: A,
    raised: &Raised,
) -> scrape_core::Result<()> {
    let call = || {
        let env = CALL_ENV.get().ok_or_else(|| Error::from_reason("no call is running"))?;
        let deref = handler.borrow_back(&env)?;
        // One scope per call, so that a long chunk does not keep every argument alive.
        EscapableHandleScope::with(&env, deref, |_scope, deref| {
            let handler = Function::<A, Unknown<'_>>::from_unknown(deref.call(())?)?;
            refuse_thenable(env, handler.apply((), argument)?)
        })
    };
    call().map_err(|error| {
        *raised.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
        scrape_core::Error::handler_error("a JavaScript handler threw")
    })
}

/// `then` of a thenable, which takes a callback for each of the two outcomes.
type Then<'a> = Function<'a, FnArgs<(Function<'a, (), ()>, Function<'a, (), ()>)>, Unknown<'a>>;

/// Refuses a promise returned by a handler: the edits are applied when the handler returns, so
/// what it does after an `await` cannot count.
fn refuse_thenable(env: Env, returned: Unknown<'_>) -> Result<()> {
    if !matches!(returned.get_type()?, ValueType::Object | ValueType::Function) {
        return Ok(());
    }
    let promise = returned.coerce_to_object()?;
    let then: Unknown<'_> = promise.get_named_property("then")?;
    if then.get_type()? != ValueType::Function {
        return Ok(());
    }
    // Handled, so that a later rejection is not reported on top of the thrown TypeError.
    let ignore = env.create_function_from_closure::<(), (), _>("ignore", |_| Ok(()))?;
    Then::from_unknown(then)?.apply(promise, (ignore, ignore).into())?;
    env.throw_type_error("handler returned a promise; handlers must be synchronous", None)?;
    Err(Error::from_status(Status::PendingException))
}

/// Gives the stream object a handler to hold, and returns the weak way to it for the rewriter.
fn hold_handler(env: Env, stream: &mut Object<'_>, handler: Unknown<'_>) -> Result<WeakHandler> {
    if handler.get_type()? != ValueType::Function {
        return Err(Error::new(Status::InvalidArg, "handler: function expected"));
    }
    // A new symbol for every handler; the property is neither enumerable nor writable.
    let key = env.create_symbol(Some("handler"))?;
    stream.define_properties(&[Property::new()
        .with_name(&env, key)?
        .with_napi_value(&env, handler)?
        .with_property_attributes(PropertyAttributes::Default)])?;

    let constructor: Function<'_, Unknown<'_>, Unknown<'_>> =
        env.get_global()?.get_named_property("WeakRef")?;
    let weak = constructor.new_instance(handler)?.coerce_to_object()?;
    let deref: Function<'_, (), Unknown<'static>> = weak.get_named_property("deref")?;
    deref.bind(weak)?.create_ref()
}

fn refused(reason: &str) -> Error {
    Error::new(Status::GenericFailure, reason)
}

/// Where the core parser is. It is taken out for every `write` and `end`, so that a handler which
/// calls back into the stream gets an error.
enum Slot {
    Idle(CoreStreamingSoup),
    Running(Box<CoreStreamingSoup<Processing>>),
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
            Self::Busy => "the stream cannot be used from its own handler",
            Self::Ended => "the stream has ended",
            Self::Failed => "the stream failed on an earlier call",
        }
    }
}

/// Options of a `StreamingSoup`.
#[napi(object)]
#[derive(Debug, Clone, Default)]
pub struct StreamingOptions {
    /// Limit of the memory the parser holds, in bytes, an integer from 0 to 4294967295.
    /// Default: 67108864
    pub max_memory: Option<f64>,
}

/// How new content is read.
#[napi(object)]
#[derive(Debug, Clone, Default)]
pub struct ContentOptions {
    /// Insert the content as HTML instead of escaping it. Default: false
    pub html: Option<bool>,
}

/// Parses and rewrites HTML chunk by chunk without building a document.
///
/// Register the handlers, write the chunks, then call `end`. The bytes that `write` and `end`
/// return, put together, are the rewritten document. A handler that throws ends the stream, and
/// `write` or `end` throws what the handler threw.
///
/// Attribute selectors compare values as written in the source, and text arrives undecoded.
///
/// @example
/// ```javascript
/// const stream = new StreamingSoup();
/// stream.onElement("a[href]", (el) => el.setAttribute("rel", "noopener"));
/// const out = [stream.write(chunk), stream.end()];
/// ```
#[napi]
pub struct StreamingSoup {
    slot: RefCell<Slot>,
    output: Arc<Mutex<Vec<u8>>>,
    raised: Raised,
}

#[napi]
impl StreamingSoup {
    /// Create a stream.
    ///
    /// @param options - Optional memory limit
    ///
    /// # Errors
    ///
    /// Returns an error if the options are rejected.
    #[napi(constructor)]
    pub fn new(
        #[napi(ts_arg_type = "StreamingOptions | undefined | null")] options: Option<Unknown<'_>>,
    ) -> Result<Self> {
        let options: StreamingOptions = options_from_arg(options, "options")?;
        let mut config = StreamingConfig::new();
        if let Some(limit) = options.max_memory {
            config = config.max_memory(checked_u32(limit, "maxMemory")? as usize);
        }
        Ok(Self {
            slot: RefCell::new(Slot::Idle(CoreStreamingSoup::with_config(config))),
            output: Arc::default(),
            raised: Arc::default(),
        })
    }

    /// Call `handler` for every element that matches the selector.
    ///
    /// The element can be used only until the handler returns, so the handler must be synchronous:
    /// a promise it returns makes `write` or `end` throw a `TypeError`.
    ///
    /// @param selector - CSS selector; sibling combinators and pseudo-classes that need later
    ///   input, such as `:last-child`, are rejected
    /// @param handler - Called with the element
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is rejected or a chunk has been written already.
    #[napi(js_name = "onElement")]
    pub fn on_element(
        &self,
        env: Env,
        mut this: This<'_>,
        selector: String,
        #[napi(ts_arg_type = "(el: StreamingElement) => void")] handler: Unknown<'_>,
    ) -> Result<()> {
        let handler = hold_handler(env, &mut this.object, handler)?;
        let raised = Arc::clone(&self.raised);
        self.register(|soup| {
            soup.on_element(&selector, move |element| {
                let detached = Rc::new(RefCell::new(Some(element.detach())));
                let handle = StreamingElement { detached: Rc::clone(&detached) };
                let outcome = call_handler(&handler, handle, &raised);
                // Taken even after a throw, so that a kept element cannot be used.
                let detached = detached.borrow_mut().take();
                outcome?;
                detached.map_or(Ok(()), |detached| element.apply(detached))
            })
            .map(drop)
        })
    }

    /// Call `handler` with the text inside elements that match the selector.
    ///
    /// One text node may arrive in several pieces. The handler must be synchronous, as for
    /// `onElement`.
    ///
    /// @param selector - CSS selector
    /// @param handler - Called with each piece, as written in the source
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is rejected or a chunk has been written already.
    #[napi(js_name = "onText")]
    pub fn on_text(
        &self,
        env: Env,
        mut this: This<'_>,
        selector: String,
        #[napi(ts_arg_type = "(text: string) => void")] handler: Unknown<'_>,
    ) -> Result<()> {
        let handler = hold_handler(env, &mut this.object, handler)?;
        let raised = Arc::clone(&self.raised);
        self.register(|soup| {
            soup.on_text(&selector, move |text| call_handler(&handler, text.to_owned(), &raised))
                .map(drop)
        })
    }

    /// Process a chunk of the document. Tags and text may be split anywhere between chunks.
    ///
    /// @param chunk - Bytes of the document
    /// @returns The rewritten output that is available so far
    ///
    /// # Errors
    ///
    /// Returns what a handler threw, or an error if the memory limit is exceeded or the stream
    /// cannot be used. The stream is unusable after a failure.
    #[napi]
    pub fn write(&self, env: Env, chunk: Buffer) -> Result<Buffer> {
        // A handler can change the caller's buffer while the rewriter would be reading it.
        let chunk = chunk.to_vec();
        let mut processor = self.take_processor()?;
        let _scope = EnvScope::enter(env);
        match processor.write(&chunk) {
            Ok(()) => {
                self.slot.replace(Slot::Running(processor));
                Ok(self.take_output())
            }
            Err(error) => Err(self.fail(error)),
        }
    }

    /// Process the rest of the input and close the stream.
    ///
    /// @returns The rest of the rewritten output
    ///
    /// # Errors
    ///
    /// As `write`.
    #[napi]
    pub fn end(&self, env: Env) -> Result<Buffer> {
        let processor = self.take_processor()?;
        let _scope = EnvScope::enter(env);
        match processor.end() {
            Ok(_) => {
                self.slot.replace(Slot::Ended);
                Ok(self.take_output())
            }
            Err(error) => Err(self.fail(error)),
        }
    }
}

impl StreamingSoup {
    fn register(
        &self,
        add: impl FnOnce(&mut CoreStreamingSoup) -> scrape_core::Result<()>,
    ) -> Result<()> {
        match &mut *self.slot.borrow_mut() {
            Slot::Idle(soup) => add(soup).map_err(IntoNapiError::into_napi_error),
            other => Err(refused(other.refusal())),
        }
    }

    /// Takes the parser out for one call, starting it on the first one.
    fn take_processor(&self) -> Result<Box<CoreStreamingSoup<Processing>>> {
        match self.slot.replace(Slot::Busy) {
            Slot::Idle(soup) => {
                let output = Arc::clone(&self.output);
                Ok(Box::new(soup.start_with_output(move |bytes| {
                    output.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(bytes);
                })))
            }
            Slot::Running(processor) => Ok(processor),
            other => {
                let error = refused(other.refusal());
                self.slot.replace(other);
                Err(error)
            }
        }
    }

    fn take_output(&self) -> Buffer {
        std::mem::take(&mut *self.output.lock().unwrap_or_else(PoisonError::into_inner)).into()
    }

    fn fail(&self, error: scrape_core::Error) -> Error {
        self.slot.replace(Slot::Failed);
        self.raised
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or_else(|| error.into_napi_error())
    }
}

/// The element a handler of `StreamingSoup.onElement` receives.
///
/// Its edits are applied when the handler returns; reads reflect earlier edits. Every method
/// throws once the handler has returned.
#[napi]
pub struct StreamingElement {
    detached: Rc<RefCell<Option<DetachedElement>>>,
}

impl StreamingElement {
    fn with<T>(&self, operate: impl FnOnce(&mut DetachedElement) -> T) -> Result<T> {
        self.detached
            .borrow_mut()
            .as_mut()
            .map(operate)
            .ok_or_else(|| refused("the element can only be used inside its handler"))
    }

    fn insert(
        &self,
        content: &str,
        options: Option<Unknown<'_>>,
        place: fn(&mut DetachedElement, &str, ContentType),
    ) -> Result<()> {
        let options: ContentOptions = options_from_arg(options, "options")?;
        let content_type =
            if options.html.unwrap_or_default() { ContentType::Html } else { ContentType::Text };
        self.with(|element| place(element, content, content_type))
    }
}

#[napi]
impl StreamingElement {
    /// Get the tag name.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned, as every method of this class does.
    #[napi(js_name = "tagName")]
    pub fn tag_name(&self) -> Result<String> {
        self.with(|element| element.tag_name())
    }

    /// Check if the element has an attribute.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[napi(js_name = "hasAttribute")]
    pub fn has_attribute(&self, name: String) -> Result<bool> {
        self.with(|element| element.has_attribute(&name))
    }

    /// Get an attribute value with character references decoded, or null.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[napi(js_name = "getAttribute")]
    pub fn get_attribute(&self, name: String) -> Result<Option<String>> {
        self.with(|element| element.get_attribute(&name))
    }

    /// Get all attributes as `[name, value]` pairs.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[napi(ts_return_type = "Array<[string, string]>")]
    pub fn attributes(&self) -> Result<Vec<Vec<String>>> {
        self.with(|element| element.attributes().map(|(name, value)| vec![name, value]).collect())
    }

    /// Set an attribute; the value is plain text and is escaped in the output.
    ///
    /// # Errors
    ///
    /// Returns an error if the name is invalid or the handler has returned.
    #[napi(js_name = "setAttribute")]
    pub fn set_attribute(&self, name: String, value: String) -> Result<()> {
        self.with(|element| element.set_attribute(&name, &value))?
            .map_err(IntoNapiError::into_napi_error)
    }

    /// Remove an attribute, if it exists.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[napi(js_name = "removeAttribute")]
    pub fn remove_attribute(&self, name: String) -> Result<()> {
        self.with(|element| element.remove_attribute(&name))
    }

    /// Insert content before the element.
    ///
    /// # Errors
    ///
    /// Returns an error if the options are rejected or the handler has returned.
    #[napi]
    pub fn before(
        &self,
        content: String,
        #[napi(ts_arg_type = "ContentOptions | undefined | null")] options: Option<Unknown<'_>>,
    ) -> Result<()> {
        self.insert(&content, options, DetachedElement::before)
    }

    /// Insert content after the element.
    ///
    /// # Errors
    ///
    /// Returns an error if the options are rejected or the handler has returned.
    #[napi]
    pub fn after(
        &self,
        content: String,
        #[napi(ts_arg_type = "ContentOptions | undefined | null")] options: Option<Unknown<'_>>,
    ) -> Result<()> {
        self.insert(&content, options, DetachedElement::after)
    }

    /// Insert content as the first child of the element.
    ///
    /// # Errors
    ///
    /// Returns an error if the options are rejected or the handler has returned.
    #[napi]
    pub fn prepend(
        &self,
        content: String,
        #[napi(ts_arg_type = "ContentOptions | undefined | null")] options: Option<Unknown<'_>>,
    ) -> Result<()> {
        self.insert(&content, options, DetachedElement::prepend)
    }

    /// Insert content as the last child of the element.
    ///
    /// # Errors
    ///
    /// Returns an error if the options are rejected or the handler has returned.
    #[napi]
    pub fn append(
        &self,
        content: String,
        #[napi(ts_arg_type = "ContentOptions | undefined | null")] options: Option<Unknown<'_>>,
    ) -> Result<()> {
        self.insert(&content, options, DetachedElement::append)
    }

    /// Replace the children of the element.
    ///
    /// # Errors
    ///
    /// Returns an error if the options are rejected or the handler has returned.
    #[napi(js_name = "setInnerContent")]
    pub fn set_inner_content(
        &self,
        content: String,
        #[napi(ts_arg_type = "ContentOptions | undefined | null")] options: Option<Unknown<'_>>,
    ) -> Result<()> {
        self.insert(&content, options, DetachedElement::set_inner_content)
    }

    /// Replace the element with the content.
    ///
    /// # Errors
    ///
    /// Returns an error if the options are rejected or the handler has returned.
    #[napi]
    pub fn replace(
        &self,
        content: String,
        #[napi(ts_arg_type = "ContentOptions | undefined | null")] options: Option<Unknown<'_>>,
    ) -> Result<()> {
        self.insert(&content, options, DetachedElement::replace)
    }

    /// Remove the element and its content.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[napi]
    pub fn remove(&self) -> Result<()> {
        self.with(DetachedElement::remove)
    }

    /// Remove the element but keep its content.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[napi(js_name = "removeAndKeepContent")]
    pub fn remove_and_keep_content(&self) -> Result<()> {
        self.with(DetachedElement::remove_and_keep_content)
    }
}
