//! Chunked parsing and rewriting with JavaScript handlers.
//!
//! The core runs its handlers while a chunk is written. A handler edits an owned copy of what it
//! was called for, which is applied when it returns.
//!
//! The JavaScript stream object is the only strong holder of its handlers, and Rust reads them
//! through `WeakRef`. A value held by Rust is a root of the garbage collector, and a handler that
//! refers to its stream would keep an abandoned stream alive.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
};

use js_sys::{Array, Function, Object, WeakRef};
use scrape_core::{
    ContentType, DetachedElement, MemoryLimitAction, SlotRefusal, StreamSlot,
    StreamingComment as CoreStreamingComment, StreamingConfig,
    StreamingDoctype as CoreStreamingDoctype, StreamingDocumentEnd as CoreStreamingDocumentEnd,
    StreamingEndTag as CoreStreamingEndTag, StreamingPassThrough as CoreStreamingPassThrough,
    StreamingSoup as CoreStreamingSoup, streaming::state::Processing,
};
use wasm_bindgen::{JsCast, prelude::*};

use crate::{
    error::{js_error, stream_error, string_arg, type_error},
    options::{Options, bytes_arg},
};

/// What a handler threw, carried past the core, which keeps only a message.
type Raised = Arc<Mutex<Option<JsValue>>>;

// wasm-bindgen does not pass `this` to an exported method, so only JavaScript can attach a
// handler to the stream object, and root that object while its handlers can run.
#[wasm_bindgen(inline_js = r"
const handlers = Symbol('handlers');
const installed = Symbol('installed');
// A stack, because a handler can call write on another stream or on its own.
const running = [];
export function refuseThenable(value) {
    if (typeof value?.then !== 'function') return;
    // Handled, so that a later rejection is not reported on top of the thrown TypeError.
    value.then(() => {}, () => {});
    throw new TypeError('handler returned a promise; handlers must be synchronous');
}
export function holdHandlers(prototype) {
    // Every call of the exported init reaches this again.
    if (Object.hasOwn(prototype, installed)) return;
    prototype[installed] = true;
    const wrap = (name, around) => {
        const method = prototype[name];
        prototype[name] = {
            [name](...args) {
                return around(this, method, args);
            },
        }[name];
    };
    // The position of the handler among the arguments.
    for (const [name, position] of [
        ['onElement', 1],
        ['onText', 1],
        ['onEndTag', 1],
        ['onPassThrough', 0],
        ['onDoctype', 0],
        ['onComment', 0],
        ['onDocumentEnd', 0],
    ]) {
        wrap(name, (stream, register, args) => {
            // Created first: a stream that cannot hold a handler must not register one.
            const held = (stream[handlers] ||= []);
            register.apply(stream, args);
            held.push(args[position]);
        });
    }
    for (const name of ['write', 'end']) {
        wrap(name, (stream, call, args) => {
            running.push(stream);
            try {
                return call.apply(stream, args);
            } finally {
                running.pop();
            }
        });
    }
}
")]
extern "C" {
    #[wasm_bindgen(js_name = holdHandlers)]
    fn hold_handlers(prototype: &Object);

    /// The edits are applied when a handler returns, so what it does after an `await` cannot count.
    #[wasm_bindgen(js_name = refuseThenable, catch)]
    fn refuse_thenable(returned: &JsValue) -> Result<(), JsValue>;
}

/// Makes every stream object hold the handlers registered on it.
pub fn install_handler_holding() {
    // An instance is the only way from Rust to the prototype of an exported class.
    let instance = JsValue::from(StreamingSoup::with_config(StreamingConfig::new()));
    hold_handlers(&Object::get_prototype_of(&instance));
}

fn call_handler(
    handler: &WeakRef<Function>,
    argument: &JsValue,
    raised: &Raised,
) -> scrape_core::Result<()> {
    let outcome = handler.deref().map_or_else(
        || Err(js_error("the handler was collected")),
        |handler| handler.call1(&JsValue::UNDEFINED, argument),
    );
    outcome.and_then(|returned| refuse_thenable(&returned)).map_err(|thrown| {
        *raised.lock().unwrap_or_else(PoisonError::into_inner) = Some(thrown);
        scrape_core::Error::handler_error("a JavaScript handler threw")
    })
}

fn weak_handler(handler: JsValue) -> Result<WeakRef<Function>, JsValue> {
    let handler: Function =
        handler.dyn_into().map_err(|_| type_error("handler: function expected"))?;
    Ok(WeakRef::new(&handler))
}

fn refused(refusal: SlotRefusal) -> JsValue {
    js_error(refusal)
}

/// A value lent to a handler: the object the handler gets is empty once it has returned.
type Lent<T> = Rc<RefCell<Option<T>>>;

/// Calls a handler with a wrapper of `value` and returns the value with the edits of the handler.
/// The wrapper cannot be used afterwards, also if the handler threw.
fn lend<T, W: Into<JsValue>>(
    value: T,
    wrap: impl FnOnce(Lent<T>) -> W,
    handler: &WeakRef<Function>,
    raised: &Raised,
) -> scrape_core::Result<Option<T>> {
    let lent = Rc::new(RefCell::new(Some(value)));
    let outcome = call_handler(handler, &wrap(Rc::clone(&lent)).into(), raised);
    let value = lent.borrow_mut().take();
    outcome.map(|()| value)
}

fn with_lent<T, R>(
    lent: &Lent<T>,
    name: &str,
    operate: impl FnOnce(&mut T) -> R,
) -> Result<R, JsValue> {
    lent.borrow_mut()
        .as_mut()
        .map(operate)
        .ok_or_else(|| js_error(format_args!("the {name} can only be used inside its handler")))
}

fn content_type(options: JsValue) -> Result<ContentType, JsValue> {
    let html = Options::from_arg(options, "options")?.flag("html")?.unwrap_or_default();
    Ok(if html { ContentType::Html } else { ContentType::Text })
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
#[wasm_bindgen]
pub struct StreamingSoup {
    slot: RefCell<StreamSlot>,
    output: Arc<Mutex<Vec<u8>>>,
    raised: Raised,
    passed_through: Cell<bool>,
}

#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
impl StreamingSoup {
    /// Creates a stream.
    ///
    /// @param options - Optional memory limit and encoding
    ///
    /// # Errors
    ///
    /// Returns an error if the options are rejected.
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_optional_param_type = "StreamingOptions")] options: JsValue,
    ) -> Result<Self, JsValue> {
        let options = Options::from_arg(options, "options")?;
        let mut config = StreamingConfig::new();
        if let Some(limit) = options.integer("maxMemory")? {
            config = config.max_memory(limit as usize);
        }
        if let Some(label) = options.string("encoding")? {
            config = config.encoding(label);
        }
        if options.flag("passThroughOnMemoryLimit")?.unwrap_or_default() {
            config = config.on_memory_limit(MemoryLimitAction::PassThrough);
        }
        Ok(Self::with_config(config))
    }

    /// Whether the memory limit was reached and input is copied to the output unchanged. Inside
    /// a handler, the value from before the current call.
    #[wasm_bindgen(getter, js_name = "passedThrough")]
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
    /// Returns an error if an argument is rejected or a chunk has been written already.
    #[wasm_bindgen(js_name = "onElement")]
    pub fn on_element(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
        #[wasm_bindgen(unchecked_param_type = "(el: StreamingElement) => void")] handler: JsValue,
    ) -> Result<(), JsValue> {
        let selector = string_arg(&selector, "selector")?;
        let handler = weak_handler(handler)?;
        let raised = Arc::clone(&self.raised);
        self.register(|soup| {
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
    /// Returns an error if an argument is rejected or a chunk has been written already.
    #[wasm_bindgen(js_name = "onText")]
    pub fn on_text(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
        #[wasm_bindgen(unchecked_param_type = "(text: string) => void")] handler: JsValue,
    ) -> Result<(), JsValue> {
        let selector = string_arg(&selector, "selector")?;
        let handler = weak_handler(handler)?;
        let raised = Arc::clone(&self.raised);
        self.register(|soup| {
            soup.on_text(&selector, move |text| {
                call_handler(&handler, &JsValue::from_str(text), &raised)
            })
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
    /// Returns an error if an argument is rejected or a chunk has been written already.
    #[wasm_bindgen(js_name = "onEndTag")]
    pub fn on_end_tag(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] selector: JsValue,
        #[wasm_bindgen(unchecked_param_type = "(end: StreamingEndTag) => void")] handler: JsValue,
    ) -> Result<(), JsValue> {
        let selector = string_arg(&selector, "selector")?;
        let handler = weak_handler(handler)?;
        let raised = Arc::clone(&self.raised);
        self.register(|soup| {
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
    /// Returns an error if an argument is rejected or a chunk has been written already.
    #[wasm_bindgen(js_name = "onPassThrough")]
    pub fn on_pass_through(
        &self,
        #[wasm_bindgen(unchecked_param_type = "(pass: StreamingPassThrough) => void")]
        handler: JsValue,
    ) -> Result<(), JsValue> {
        let handler = weak_handler(handler)?;
        let raised = Arc::clone(&self.raised);
        self.register(|soup| {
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
    /// Returns an error if an argument is rejected or a chunk has been written already.
    #[wasm_bindgen(js_name = "onDoctype")]
    pub fn on_doctype(
        &self,
        #[wasm_bindgen(unchecked_param_type = "(doctype: StreamingDoctype) => void")]
        handler: JsValue,
    ) -> Result<(), JsValue> {
        let handler = weak_handler(handler)?;
        let raised = Arc::clone(&self.raised);
        self.register(|soup| {
            soup.on_doctype(move |doctype| {
                let doctype = StreamingDoctype { inner: doctype.clone() };
                call_handler(&handler, &doctype.into(), &raised)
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
    /// Returns an error if an argument is rejected or a chunk has been written already.
    #[wasm_bindgen(js_name = "onComment")]
    pub fn on_comment(
        &self,
        #[wasm_bindgen(unchecked_param_type = "(comment: StreamingComment) => void")]
        handler: JsValue,
    ) -> Result<(), JsValue> {
        let handler = weak_handler(handler)?;
        let raised = Arc::clone(&self.raised);
        self.register(|soup| {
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
    /// Returns an error if an argument is rejected or a chunk has been written already.
    #[wasm_bindgen(js_name = "onDocumentEnd")]
    pub fn on_document_end(
        &self,
        #[wasm_bindgen(unchecked_param_type = "(end: StreamingDocumentEnd) => void")]
        handler: JsValue,
    ) -> Result<(), JsValue> {
        let handler = weak_handler(handler)?;
        let raised = Arc::clone(&self.raised);
        self.register(|soup| {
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
    pub fn write(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Uint8Array")] chunk: JsValue,
    ) -> Result<Vec<u8>, JsValue> {
        let chunk = bytes_arg(&chunk, "chunk")?;
        let mut processor = self.take_processor()?;
        match processor.write(&chunk) {
            Ok(()) => {
                self.passed_through.set(processor.passed_through());
                drop(self.slot.borrow_mut().restore(processor));
                Ok(self.take_output())
            }
            Err(error) => Err(self.fail(&error)),
        }
    }

    /// Process the rest of the input and close the stream.
    ///
    /// @returns The rest of the rewritten output
    ///
    /// # Errors
    ///
    /// As `write`.
    pub fn end(&self) -> Result<Vec<u8>, JsValue> {
        let processor = self.take_processor()?;
        match processor.end() {
            Ok(finished) => {
                self.passed_through.set(finished.stats().passed_through);
                drop(self.slot.borrow_mut().finish());
                Ok(self.take_output())
            }
            Err(error) => Err(self.fail(&error)),
        }
    }
}

impl StreamingSoup {
    fn with_config(config: StreamingConfig) -> Self {
        Self {
            slot: RefCell::new(StreamSlot::new(CoreStreamingSoup::with_config(config))),
            output: Arc::default(),
            raised: Arc::default(),
            passed_through: Cell::new(false),
        }
    }

    fn register(
        &self,
        add: impl FnOnce(&mut CoreStreamingSoup) -> scrape_core::Result<()>,
    ) -> Result<(), JsValue> {
        self.slot.borrow_mut().register(add).map_err(refused)?.map_err(|error| stream_error(&error))
    }

    /// Takes the parser out for one call, starting it on the first one.
    fn take_processor(&self) -> Result<CoreStreamingSoup<Processing>, JsValue> {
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

    fn take_output(&self) -> Vec<u8> {
        std::mem::take(&mut *self.output.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn fail(&self, error: &scrape_core::Error) -> JsValue {
        drop(self.slot.borrow_mut().fail());
        self.raised
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or_else(|| stream_error(error))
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
#[wasm_bindgen]
pub struct StreamingElement {
    detached: Lent<DetachedElement>,
}

impl StreamingElement {
    fn with<T>(&self, operate: impl FnOnce(&mut DetachedElement) -> T) -> Result<T, JsValue> {
        with_lent(&self.detached, "element", operate)
    }

    fn insert(
        &self,
        content: &JsValue,
        options: JsValue,
        place: fn(&mut DetachedElement, &str, ContentType),
    ) -> Result<(), JsValue> {
        let content = string_arg(content, "content")?;
        let content_type = content_type(options)?;
        self.with(|element| place(element, &content, content_type))
    }
}

#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
impl StreamingElement {
    /// Get the tag name.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned, as every method of this class does.
    #[wasm_bindgen(js_name = "tagName")]
    pub fn tag_name(&self) -> Result<String, JsValue> {
        self.with(|element| element.tag_name())
    }

    /// Check if the element has an attribute.
    ///
    /// # Errors
    ///
    /// Returns an error for a name that is not a string or after the handler has returned.
    #[wasm_bindgen(js_name = "hasAttribute")]
    pub fn has_attribute(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
    ) -> Result<bool, JsValue> {
        let name = string_arg(&name, "name")?;
        self.with(|element| element.has_attribute(&name))
    }

    /// Get an attribute value with character references decoded, or undefined.
    ///
    /// # Errors
    ///
    /// As `hasAttribute`.
    #[wasm_bindgen(js_name = "getAttribute")]
    pub fn get_attribute(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
    ) -> Result<Option<String>, JsValue> {
        let name = string_arg(&name, "name")?;
        self.with(|element| element.get_attribute(&name))
    }

    /// Get all attributes as `[name, value]` pairs.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[wasm_bindgen(unchecked_return_type = "[string, string][]")]
    pub fn attributes(&self) -> Result<Array, JsValue> {
        self.with(|element| {
            element
                .attributes()
                .map(|(name, value)| Array::of2(&name.into(), &value.into()))
                .collect()
        })
    }

    /// Set an attribute; the value is plain text and is escaped in the output.
    ///
    /// # Errors
    ///
    /// Returns an error if the name is invalid or the handler has returned.
    #[wasm_bindgen(js_name = "setAttribute")]
    pub fn set_attribute(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
        #[wasm_bindgen(unchecked_param_type = "string")] value: JsValue,
    ) -> Result<(), JsValue> {
        let name = string_arg(&name, "name")?;
        let value = string_arg(&value, "value")?;
        self.with(|element| element.set_attribute(&name, &value))?
            .map_err(|error| stream_error(&error))
    }

    /// Remove an attribute, if it exists.
    ///
    /// # Errors
    ///
    /// As `hasAttribute`.
    #[wasm_bindgen(js_name = "removeAttribute")]
    pub fn remove_attribute(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] name: JsValue,
    ) -> Result<(), JsValue> {
        let name = string_arg(&name, "name")?;
        self.with(|element| element.remove_attribute(&name))
    }

    /// Insert content before the element.
    ///
    /// # Errors
    ///
    /// Returns an error if an argument is rejected or the handler has returned.
    pub fn before(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        self.insert(&content, options, DetachedElement::before)
    }

    /// Insert content after the element.
    ///
    /// See the class notes on elements without an end tag.
    ///
    /// # Errors
    ///
    /// As `before`.
    pub fn after(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        self.insert(&content, options, DetachedElement::after)
    }

    /// Insert content as the first child of the element.
    ///
    /// # Errors
    ///
    /// As `before`.
    pub fn prepend(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        self.insert(&content, options, DetachedElement::prepend)
    }

    /// Insert content as the last child of the element.
    ///
    /// See the class notes on elements without an end tag.
    ///
    /// # Errors
    ///
    /// As `before`.
    pub fn append(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        self.insert(&content, options, DetachedElement::append)
    }

    /// Replace the children of the element.
    ///
    /// See the class notes on elements without an end tag.
    ///
    /// # Errors
    ///
    /// As `before`.
    #[wasm_bindgen(js_name = "setInnerContent")]
    pub fn set_inner_content(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        self.insert(&content, options, DetachedElement::set_inner_content)
    }

    /// Replace the element with the content.
    ///
    /// See the class notes on elements without an end tag.
    ///
    /// # Errors
    ///
    /// As `before`.
    pub fn replace(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        self.insert(&content, options, DetachedElement::replace)
    }

    /// Remove the element and its content.
    ///
    /// See the class notes on elements without an end tag.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    pub fn remove(&self) -> Result<(), JsValue> {
        self.with(DetachedElement::remove)
    }

    /// Remove the element but keep its content.
    ///
    /// See the class notes on elements without an end tag.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[wasm_bindgen(js_name = "removeAndKeepContent")]
    pub fn remove_and_keep_content(&self) -> Result<(), JsValue> {
        self.with(DetachedElement::remove_and_keep_content)
    }
}

/// The doctype declaration a handler of `StreamingSoup.onDoctype` receives.
#[wasm_bindgen]
pub struct StreamingDoctype {
    inner: CoreStreamingDoctype,
}

#[wasm_bindgen]
impl StreamingDoctype {
    /// Get the name, lowercased, or undefined.
    pub fn name(&self) -> Option<String> {
        self.inner.name().map(String::from)
    }

    /// Get the public identifier, or undefined.
    #[wasm_bindgen(js_name = "publicId")]
    pub fn public_id(&self) -> Option<String> {
        self.inner.public_id().map(String::from)
    }

    /// Get the system identifier, or undefined.
    #[wasm_bindgen(js_name = "systemId")]
    pub fn system_id(&self) -> Option<String> {
        self.inner.system_id().map(String::from)
    }
}

/// The comment a handler of `StreamingSoup.onComment` receives.
///
/// Its edits are applied when the handler returns. Every method throws once the handler has
/// returned.
#[wasm_bindgen]
pub struct StreamingComment {
    view: Lent<CoreStreamingComment>,
}

impl StreamingComment {
    fn with<T>(&self, operate: impl FnOnce(&mut CoreStreamingComment) -> T) -> Result<T, JsValue> {
        with_lent(&self.view, "comment", operate)
    }
}

#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
impl StreamingComment {
    /// Get the text between `<!--` and `-->`, as written in the source.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned, as every method of this class does.
    pub fn text(&self) -> Result<String, JsValue> {
        self.with(|comment| comment.text().to_owned())
    }

    /// Remove the comment from the output.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    pub fn remove(&self) -> Result<(), JsValue> {
        self.with(CoreStreamingComment::remove)
    }

    /// Replace the whole comment, delimiters included.
    ///
    /// # Errors
    ///
    /// Returns an error if an argument is rejected or the handler has returned.
    pub fn replace(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        let content = string_arg(&content, "content")?;
        let content_type = content_type(options)?;
        self.with(|comment| comment.replace(&content, content_type))
    }
}

/// The end of the document, as a handler of `StreamingSoup.onDocumentEnd` receives it.
///
/// Every method throws once the handler has returned.
#[wasm_bindgen]
pub struct StreamingDocumentEnd {
    view: Lent<CoreStreamingDocumentEnd>,
}

#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
impl StreamingDocumentEnd {
    /// Append content after everything the input produced.
    ///
    /// # Errors
    ///
    /// Returns an error if an argument is rejected or the handler has returned.
    pub fn append(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        let content = string_arg(&content, "content")?;
        let content_type = content_type(options)?;
        with_lent(&self.view, "document end", |end| end.append(&content, content_type))
    }
}

/// The end tag a handler of `StreamingSoup.onEndTag` receives.
///
/// Its edits are applied when the handler returns. Every method throws once the handler has
/// returned.
#[wasm_bindgen]
pub struct StreamingEndTag {
    view: Lent<CoreStreamingEndTag>,
}

impl StreamingEndTag {
    fn with<T>(&self, operate: impl FnOnce(&mut CoreStreamingEndTag) -> T) -> Result<T, JsValue> {
        with_lent(&self.view, "end tag", operate)
    }
}

#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
impl StreamingEndTag {
    /// Get the tag name, lowercased.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned, as every method of this class does.
    #[wasm_bindgen(js_name = "tagName")]
    pub fn tag_name(&self) -> Result<String, JsValue> {
        self.with(|end_tag| end_tag.tag_name().to_owned())
    }

    /// Insert content before the end tag.
    ///
    /// # Errors
    ///
    /// Returns an error if an argument is rejected or the handler has returned.
    pub fn before(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        let content = string_arg(&content, "content")?;
        let content_type = content_type(options)?;
        self.with(|end_tag| end_tag.before(&content, content_type))
    }

    /// Insert content after the end tag.
    ///
    /// # Errors
    ///
    /// Returns an error if an argument is rejected or the handler has returned.
    pub fn after(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        let content = string_arg(&content, "content")?;
        let content_type = content_type(options)?;
        self.with(|end_tag| end_tag.after(&content, content_type))
    }
}

/// The switch to pass-through, as a handler of `StreamingSoup.onPassThrough` receives it.
///
/// Every method throws once the handler has returned.
#[wasm_bindgen]
pub struct StreamingPassThrough {
    view: Lent<CoreStreamingPassThrough>,
}

#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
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
    /// Returns an error if an argument is rejected or the handler has returned.
    pub fn append(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string")] content: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ContentOptions")] options: JsValue,
    ) -> Result<(), JsValue> {
        let content = string_arg(&content, "content")?;
        let content_type = content_type(options)?;
        with_lent(&self.view, "pass-through", |switch| switch.append(&content, content_type))
    }
}
