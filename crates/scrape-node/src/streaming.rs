//! Chunked parsing and rewriting with JavaScript handlers.
//!
//! The core runs its handlers while a chunk is written, so a handler gets its `Env` from the
//! `write` or `end` call that is on the stack, and edits an owned copy of what it was called for,
//! which is applied when the handler returns.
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

use napi::{JsSymbol, bindgen_prelude::*};
use napi_derive::napi;
use scrape_core::{
    ContentType, DetachedElement, MemoryLimitAction, SlotRefusal, StreamSlot,
    StreamingComment as CoreStreamingComment, StreamingConfig,
    StreamingDoctype as CoreStreamingDoctype, StreamingDocumentEnd as CoreStreamingDocumentEnd,
    StreamingEndTag as CoreStreamingEndTag, StreamingPassThrough as CoreStreamingPassThrough,
    StreamingSoup as CoreStreamingSoup, streaming::state::Processing,
};

use crate::{
    config::{checked_u32, options_from_arg},
    error::{IntoNapiError, require_new},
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

/// Gives the stream object a handler to hold, and returns the property that holds it and the weak
/// way to it for the rewriter.
fn hold_handler<'env>(
    env: &'env Env,
    stream: &mut Object<'_>,
    handler: Unknown<'_>,
) -> Result<(JsSymbol<'env>, WeakHandler)> {
    if handler.get_type()? != ValueType::Function {
        return Err(Error::new(Status::InvalidArg, "handler: function expected"));
    }
    // A new symbol for every handler; configurable only so that a refused handler can be dropped.
    let key = env.create_symbol(Some("handler"))?;
    stream.define_properties(&[Property::new()
        .with_name(env, key)?
        .with_napi_value(env, handler)?
        .with_property_attributes(PropertyAttributes::Configurable)])?;

    let constructor: Function<'_, Unknown<'_>, Unknown<'_>> =
        env.get_global()?.get_named_property("WeakRef")?;
    let weak = constructor.new_instance(handler)?.coerce_to_object()?;
    let deref: Function<'_, (), Unknown<'static>> = weak.get_named_property("deref")?;
    Ok((key, deref.bind(weak)?.create_ref()?))
}

fn refused(refusal: SlotRefusal) -> Error {
    Error::new(Status::GenericFailure, refusal.to_string())
}

/// A value lent to a handler: the object the handler gets is empty once it has returned.
type Lent<T> = Rc<RefCell<Option<T>>>;

/// Calls a handler with a wrapper of `value` and returns the value with the edits of the handler.
/// The wrapper cannot be used afterwards, also if the handler threw.
fn lend<T, W: ToNapiValue + 'static>(
    value: T,
    wrap: impl FnOnce(Lent<T>) -> W,
    handler: &WeakHandler,
    raised: &Raised,
) -> scrape_core::Result<Option<T>> {
    let lent = Rc::new(RefCell::new(Some(value)));
    let outcome = call_handler(handler, wrap(Rc::clone(&lent)), raised);
    let value = lent.borrow_mut().take();
    outcome.map(|()| value)
}

fn with_lent<T, R>(lent: &Lent<T>, name: &str, operate: impl FnOnce(&mut T) -> R) -> Result<R> {
    lent.borrow_mut().as_mut().map(operate).ok_or_else(|| {
        Error::new(
            Status::GenericFailure,
            format!("the {name} can only be used inside its handler"),
        )
    })
}

fn content_type(options: Option<Unknown<'_>>) -> Result<ContentType> {
    let options: ContentOptions = options_from_arg(options, "options")?;
    Ok(if options.html.unwrap_or_default() { ContentType::Html } else { ContentType::Text })
}

/// Options of a `StreamingSoup`.
#[napi(object)]
#[derive(Debug, Clone, Default)]
pub struct StreamingOptions {
    /// Limit of the memory the parser holds, in bytes, an integer from 0 to 4294967295. A limit
    /// below about 4 KiB can be too small even for a short document. Default: 67108864
    pub max_memory: Option<f64>,

    /// Label of the encoding of the input, such as the charset of a `Content-Type` header. A byte
    /// order mark wins over it, and it wins over a `meta` declaration. A label that names no
    /// encoding is ignored
    pub encoding: Option<String>,

    /// At the memory limit, copy the rest of the input to the output unchanged instead of
    /// failing. No handler runs on the rest except `onPassThrough`, so do not use it with
    /// handlers that remove unsafe content. Default: false
    pub pass_through_on_memory_limit: Option<bool>,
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
/// Selectors are matched from the start tag alone, so combinators and pseudo-classes that depend
/// on other elements, such as `:first-child`, are rejected. Character references in attribute
/// values are decoded before the comparison. Text arrives undecoded.
///
/// @example
/// ```javascript
/// const stream = new StreamingSoup();
/// stream.onElement("a[href]", (el) => el.setAttribute("rel", "noopener"));
/// const out = [stream.write(chunk), stream.end()];
/// ```
#[napi]
pub struct StreamingSoup {
    slot: RefCell<StreamSlot>,
    output: Arc<Mutex<Vec<u8>>>,
    raised: Raised,
    passed_through: Cell<bool>,
}

#[napi]
impl StreamingSoup {
    /// Create a stream.
    ///
    /// @param options - Optional memory limit and encoding
    ///
    /// # Errors
    ///
    /// Returns an error if the options are rejected.
    #[napi(constructor)]
    pub fn new(
        env: Env,
        this: This<'_>,
        #[napi(ts_arg_type = "StreamingOptions | undefined | null")] options: Option<Unknown<'_>>,
    ) -> Result<Self> {
        require_new::<Self>(env, &this, "StreamingSoup")?;
        let options: StreamingOptions = options_from_arg(options, "options")?;
        let mut config = StreamingConfig::new();
        if let Some(limit) = options.max_memory {
            config = config.max_memory(checked_u32(limit, "maxMemory")? as usize);
        }
        if let Some(label) = options.encoding {
            config = config.encoding(label);
        }
        if options.pass_through_on_memory_limit.unwrap_or_default() {
            config = config.on_memory_limit(MemoryLimitAction::PassThrough);
        }
        Ok(Self {
            slot: RefCell::new(StreamSlot::new(CoreStreamingSoup::with_config(config))),
            output: Arc::default(),
            raised: Arc::default(),
            passed_through: Cell::new(false),
        })
    }

    /// Whether the memory limit was reached and input is copied to the output unchanged. Inside
    /// a handler, the value from before the current call.
    #[napi(getter, js_name = "passedThrough")]
    pub fn passed_through(&self) -> bool {
        self.passed_through.get()
    }

    /// Call `handler` for every element that matches the selector.
    ///
    /// The element can be used only until the handler returns, so the handler must be synchronous:
    /// a promise it returns makes `write` or `end` throw a `TypeError`.
    ///
    /// @param selector - CSS selector, matched from the start tag alone; combinators and
    ///   pseudo-classes that depend on other elements, such as `:first-child`, are rejected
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
        self.register_handler(env, &mut this.object, handler, |soup, handler, raised| {
            soup.on_element(&selector, move |element| {
                let wrap = |detached| StreamingElement { detached };
                let detached = lend(element.detach(), wrap, &handler, &raised)?;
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
        self.register_handler(env, &mut this.object, handler, |soup, handler, raised| {
            soup.on_text(&selector, move |text| call_handler(&handler, text.to_owned(), &raised))
                .map(drop)
        })
    }

    /// Call `handler` at the end tag of every element that matches the selector.
    ///
    /// Void and implicitly closed elements have no end tag. The handler must be synchronous, as
    /// for `onElement`.
    ///
    /// @param selector - CSS selector, as for `onElement`
    /// @param handler - Called with the end tag, which can be used only until it returns
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is rejected or a chunk has been written already.
    #[napi(js_name = "onEndTag")]
    pub fn on_end_tag(
        &self,
        env: Env,
        mut this: This<'_>,
        selector: String,
        #[napi(ts_arg_type = "(end: StreamingEndTag) => void")] handler: Unknown<'_>,
    ) -> Result<()> {
        self.register_handler(env, &mut this.object, handler, |soup, handler, raised| {
            soup.on_end_tag(&selector, move |end_tag| {
                let wrap = |view| StreamingEndTag { view };
                if let Some(edited) = lend(end_tag.clone(), wrap, &handler, &raised)? {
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
    /// `passThroughOnMemoryLimit`. The switch can fall inside a comment, a tag or raw text such
    /// as a script, so appended content is not guaranteed to be read as markup, and a marker such
    /// as `<!-- cut -->` can end a comment early and expose its content. To be certain, use the
    /// handler only as a signal and append nothing.
    ///
    /// @param handler - Synchronous; called with the switch, which can be used only until it
    ///   returns
    ///
    /// # Errors
    ///
    /// Returns an error if a chunk has been written already.
    #[napi(js_name = "onPassThrough")]
    pub fn on_pass_through(
        &self,
        env: Env,
        mut this: This<'_>,
        #[napi(ts_arg_type = "(pass: StreamingPassThrough) => void")] handler: Unknown<'_>,
    ) -> Result<()> {
        self.register_handler(env, &mut this.object, handler, |soup, handler, raised| {
            soup.on_pass_through(move |switch| {
                let wrap = |view| StreamingPassThrough { view };
                if let Some(edited) = lend(switch.clone(), wrap, &handler, &raised)? {
                    *switch = edited;
                }
                Ok(())
            });
            Ok(())
        })
    }

    /// Call `handler` for the doctype declaration.
    ///
    /// @param handler - Synchronous; called with the doctype
    ///
    /// # Errors
    ///
    /// Returns an error if a chunk has been written already.
    #[napi(js_name = "onDoctype")]
    pub fn on_doctype(
        &self,
        env: Env,
        mut this: This<'_>,
        #[napi(ts_arg_type = "(doctype: StreamingDoctype) => void")] handler: Unknown<'_>,
    ) -> Result<()> {
        self.register_handler(env, &mut this.object, handler, |soup, handler, raised| {
            soup.on_doctype(move |doctype| {
                let doctype = StreamingDoctype { inner: doctype.clone() };
                call_handler(&handler, doctype, &raised)
            });
            Ok(())
        })
    }

    /// Call `handler` for every comment of the document.
    ///
    /// @param handler - Synchronous; called with the comment, which can be used only until it
    ///   returns
    ///
    /// # Errors
    ///
    /// Returns an error if a chunk has been written already.
    #[napi(js_name = "onComment")]
    pub fn on_comment(
        &self,
        env: Env,
        mut this: This<'_>,
        #[napi(ts_arg_type = "(comment: StreamingComment) => void")] handler: Unknown<'_>,
    ) -> Result<()> {
        self.register_handler(env, &mut this.object, handler, |soup, handler, raised| {
            soup.on_comment(move |comment| {
                let wrap = |view| StreamingComment { view };
                if let Some(edited) = lend(comment.clone(), wrap, &handler, &raised)? {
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
    /// @param handler - Synchronous; called with the end of the document
    ///
    /// # Errors
    ///
    /// Returns an error if a chunk has been written already.
    #[napi(js_name = "onDocumentEnd")]
    pub fn on_document_end(
        &self,
        env: Env,
        mut this: This<'_>,
        #[napi(ts_arg_type = "(end: StreamingDocumentEnd) => void")] handler: Unknown<'_>,
    ) -> Result<()> {
        self.register_handler(env, &mut this.object, handler, |soup, handler, raised| {
            soup.on_document_end(move |end| {
                let wrap = |view| StreamingDocumentEnd { view };
                if let Some(edited) = lend(end.clone(), wrap, &handler, &raised)? {
                    *end = edited;
                }
                Ok(())
            });
            Ok(())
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
                self.passed_through.set(processor.passed_through());
                drop(self.slot.borrow_mut().restore(processor));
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
            Ok(finished) => {
                self.passed_through.set(finished.stats().passed_through);
                drop(self.slot.borrow_mut().finish());
                Ok(self.take_output())
            }
            Err(error) => Err(self.fail(error)),
        }
    }
}

impl StreamingSoup {
    /// Registers what `add` builds around the handler. The stream object keeps the handler only if
    /// the registration is accepted.
    fn register_handler(
        &self,
        env: Env,
        stream: &mut Object<'_>,
        handler: Unknown<'_>,
        add: impl FnOnce(&mut CoreStreamingSoup, WeakHandler, Raised) -> scrape_core::Result<()>,
    ) -> Result<()> {
        let (key, weak) = hold_handler(&env, stream, handler)?;
        let raised = Arc::clone(&self.raised);
        let registered = self
            .slot
            .borrow_mut()
            .register(|soup| add(soup, weak, raised))
            .map_err(refused)
            .and_then(|added| added.map_err(IntoNapiError::into_napi_error));
        if registered.is_err() {
            stream.delete_property(key)?;
        }
        registered
    }

    /// Takes the parser out for one call, starting it on the first one.
    fn take_processor(&self) -> Result<CoreStreamingSoup<Processing>> {
        let output = Arc::clone(&self.output);
        self.slot
            .borrow_mut()
            .take(|soup| {
                soup.start_with_output(move |bytes| {
                    output.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(bytes);
                })
            })
            .map_err(refused)
    }

    fn take_output(&self) -> Buffer {
        std::mem::take(&mut *self.output.lock().unwrap_or_else(PoisonError::into_inner)).into()
    }

    fn fail(&self, error: scrape_core::Error) -> Error {
        drop(self.slot.borrow_mut().fail());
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
///
/// # Elements without an end tag
///
/// The stream does not infer optional end tags. A non-void element written without its own, such
/// as `<p>x` or an `<li>` followed by the next one, stays open until the end tag of an enclosing
/// element closes it or the input ends. Everything up to there counts as its content, so
/// `setInnerContent`, `replace` and `remove` drop the following siblings too.
///
/// Nothing tells the caller that this happened, and edits of the end of the element behave as
/// follows:
///
/// - at the end of the input, `append` and `after` content is lost;
/// - at an enclosing end tag, `append` content is written before that tag and `after` content
///   behind it, and `replace`, `remove` and `removeAndKeepContent` delete that tag;
/// - one end tag makes these changes for one element only: the outermost one it closes, its own
///   element included, that was edited with `append`, `after`, `replace`, `remove` or
///   `removeAndKeepContent`. Those of the elements inside it are dropped. Other edits of an outer
///   element, such as `setAttribute`, `prepend` or `setInnerContent`, do not count.
///
/// `before` and `prepend` are not affected. Void elements such as `<br>` and
/// `<img>` have no content, so none of this applies to them.
#[napi]
pub struct StreamingElement {
    detached: Lent<DetachedElement>,
}

impl StreamingElement {
    fn with<T>(&self, operate: impl FnOnce(&mut DetachedElement) -> T) -> Result<T> {
        with_lent(&self.detached, "element", operate)
    }

    fn insert(
        &self,
        content: &str,
        options: Option<Unknown<'_>>,
        place: fn(&mut DetachedElement, &str, ContentType),
    ) -> Result<()> {
        let content_type = content_type(options)?;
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
    /// See the class notes on elements without an end tag.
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
    /// See the class notes on elements without an end tag.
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
    /// See the class notes on elements without an end tag.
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
    /// See the class notes on elements without an end tag.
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
    /// See the class notes on elements without an end tag.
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
    /// See the class notes on elements without an end tag.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[napi(js_name = "removeAndKeepContent")]
    pub fn remove_and_keep_content(&self) -> Result<()> {
        self.with(DetachedElement::remove_and_keep_content)
    }
}

/// The doctype declaration a handler of `StreamingSoup.onDoctype` receives.
#[napi]
pub struct StreamingDoctype {
    inner: CoreStreamingDoctype,
}

#[napi]
impl StreamingDoctype {
    /// Get the name, lowercased, or null.
    #[napi]
    pub fn name(&self) -> Option<String> {
        self.inner.name().map(String::from)
    }

    /// Get the public identifier, or null.
    #[napi(js_name = "publicId")]
    pub fn public_id(&self) -> Option<String> {
        self.inner.public_id().map(String::from)
    }

    /// Get the system identifier, or null.
    #[napi(js_name = "systemId")]
    pub fn system_id(&self) -> Option<String> {
        self.inner.system_id().map(String::from)
    }
}

/// The comment a handler of `StreamingSoup.onComment` receives.
///
/// Its edits are applied when the handler returns. Every method throws once the handler has
/// returned.
#[napi]
pub struct StreamingComment {
    view: Lent<CoreStreamingComment>,
}

impl StreamingComment {
    fn with<T>(&self, operate: impl FnOnce(&mut CoreStreamingComment) -> T) -> Result<T> {
        with_lent(&self.view, "comment", operate)
    }
}

#[napi]
impl StreamingComment {
    /// Get the text between `<!--` and `-->`, as written in the source.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned, as every method of this class does.
    #[napi]
    pub fn text(&self) -> Result<String> {
        self.with(|comment| comment.text().to_owned())
    }

    /// Remove the comment from the output.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[napi]
    pub fn remove(&self) -> Result<()> {
        self.with(CoreStreamingComment::remove)
    }

    /// Replace the whole comment, delimiters included.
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
        let content_type = content_type(options)?;
        self.with(|comment| comment.replace(&content, content_type))
    }
}

/// The end of the document, as a handler of `StreamingSoup.onDocumentEnd` receives it.
///
/// Every method throws once the handler has returned.
#[napi]
pub struct StreamingDocumentEnd {
    view: Lent<CoreStreamingDocumentEnd>,
}

#[napi]
impl StreamingDocumentEnd {
    /// Append content after everything the input produced.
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
        let content_type = content_type(options)?;
        with_lent(&self.view, "document end", |end| end.append(&content, content_type))
    }
}

/// The end tag a handler of `StreamingSoup.onEndTag` receives.
///
/// Its edits are applied when the handler returns. Every method throws once the handler has
/// returned.
#[napi]
pub struct StreamingEndTag {
    view: Lent<CoreStreamingEndTag>,
}

impl StreamingEndTag {
    fn with<T>(&self, operate: impl FnOnce(&mut CoreStreamingEndTag) -> T) -> Result<T> {
        with_lent(&self.view, "end tag", operate)
    }
}

#[napi]
impl StreamingEndTag {
    /// Get the tag name, lowercased.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned, as every method of this class does.
    #[napi(js_name = "tagName")]
    pub fn tag_name(&self) -> Result<String> {
        self.with(|end_tag| end_tag.tag_name().to_owned())
    }

    /// Insert content before the end tag.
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
        let content_type = content_type(options)?;
        self.with(|end_tag| end_tag.before(&content, content_type))
    }

    /// Insert content after the end tag.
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
        let content_type = content_type(options)?;
        self.with(|end_tag| end_tag.after(&content, content_type))
    }
}

/// The switch to pass-through, as a handler of `StreamingSoup.onPassThrough` receives it.
///
/// Every method throws once the handler has returned.
#[napi]
pub struct StreamingPassThrough {
    view: Lent<CoreStreamingPassThrough>,
}

#[napi]
impl StreamingPassThrough {
    /// Write content before the first unchanged byte.
    ///
    /// The switch can fall inside a comment, a tag or raw text such as a script, so appended
    /// content is not guaranteed to be read as markup, and a marker such as `<!-- cut -->` can
    /// end a comment early and expose its content. To be certain, use the handler only as a
    /// signal and append nothing.
    ///
    /// Never append untrusted data: escaping does not make it safe there, and inside a script
    /// even escaped text runs as code.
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
        let content_type = content_type(options)?;
        with_lent(&self.view, "pass-through", |switch| switch.append(&content, content_type))
    }
}
