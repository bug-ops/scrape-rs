//! Chunked parsing and rewriting with JavaScript handlers.
//!
//! The core runs its handlers while a chunk is written. A handler edits an owned copy of the
//! element, which is applied when it returns.
//!
//! The JavaScript stream object is the only strong holder of its handlers, and Rust reads them
//! through `WeakRef`. A value held by Rust is a root of the garbage collector, and a handler that
//! refers to its stream would keep an abandoned stream alive.

use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
};

use js_sys::{Array, Function, Object, WeakRef};
use scrape_core::{
    ContentType, DetachedElement, StreamingConfig, StreamingSoup as CoreStreamingSoup,
    streaming::state::Processing,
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
    for (const name of ['onElement', 'onText']) {
        wrap(name, (stream, register, args) => {
            // Created first: a stream that cannot hold a handler must not register one.
            const held = (stream[handlers] ||= []);
            register.apply(stream, args);
            held.push(args[1]);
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

/// Where the core parser is. It is taken out for every `write` and `end`, so that a handler which
/// calls back into the stream gets an error.
enum Slot {
    Idle(Box<CoreStreamingSoup>),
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
#[wasm_bindgen]
pub struct StreamingSoup {
    slot: RefCell<Slot>,
    output: Arc<Mutex<Vec<u8>>>,
    raised: Raised,
}

#[wasm_bindgen]
#[expect(clippy::needless_pass_by_value, reason = "wasm-bindgen passes arguments by value")]
impl StreamingSoup {
    /// Creates a stream.
    ///
    /// @param options - Optional memory limit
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
        Ok(Self::with_config(config))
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
                let detached = Rc::new(RefCell::new(Some(element.detach())));
                let handle = StreamingElement { detached: Rc::clone(&detached) };
                let outcome = call_handler(&handler, &handle.into(), &raised);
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
                self.slot.replace(Slot::Running(processor));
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
            Ok(_) => {
                self.slot.replace(Slot::Ended);
                Ok(self.take_output())
            }
            Err(error) => Err(self.fail(&error)),
        }
    }
}

impl StreamingSoup {
    fn with_config(config: StreamingConfig) -> Self {
        Self {
            slot: RefCell::new(Slot::Idle(Box::new(CoreStreamingSoup::with_config(config)))),
            output: Arc::default(),
            raised: Arc::default(),
        }
    }

    fn register(
        &self,
        add: impl FnOnce(&mut CoreStreamingSoup) -> scrape_core::Result<()>,
    ) -> Result<(), JsValue> {
        match &mut *self.slot.borrow_mut() {
            Slot::Idle(soup) => add(soup).map_err(|error| stream_error(&error)),
            other => Err(js_error(other.refusal())),
        }
    }

    /// Takes the parser out for one call, starting it on the first one.
    fn take_processor(&self) -> Result<Box<CoreStreamingSoup<Processing>>, JsValue> {
        match self.slot.replace(Slot::Busy) {
            Slot::Idle(soup) => {
                let output = Arc::clone(&self.output);
                Ok(Box::new(soup.start_with_output(move |bytes| {
                    output.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(bytes);
                })))
            }
            Slot::Running(processor) => Ok(processor),
            other => {
                let error = js_error(other.refusal());
                self.slot.replace(other);
                Err(error)
            }
        }
    }

    fn take_output(&self) -> Vec<u8> {
        std::mem::take(&mut *self.output.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn fail(&self, error: &scrape_core::Error) -> JsValue {
        self.slot.replace(Slot::Failed);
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
#[wasm_bindgen]
pub struct StreamingElement {
    detached: Rc<RefCell<Option<DetachedElement>>>,
}

impl StreamingElement {
    fn with<T>(&self, operate: impl FnOnce(&mut DetachedElement) -> T) -> Result<T, JsValue> {
        self.detached
            .borrow_mut()
            .as_mut()
            .map(operate)
            .ok_or_else(|| js_error("the element can only be used inside its handler"))
    }

    fn insert(
        &self,
        content: &JsValue,
        options: JsValue,
        place: fn(&mut DetachedElement, &str, ContentType),
    ) -> Result<(), JsValue> {
        let content = string_arg(content, "content")?;
        let html = Options::from_arg(options, "options")?.flag("html")?.unwrap_or_default();
        let content_type = if html { ContentType::Html } else { ContentType::Text };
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
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    pub fn remove(&self) -> Result<(), JsValue> {
        self.with(DetachedElement::remove)
    }

    /// Remove the element but keep its content.
    ///
    /// # Errors
    ///
    /// Returns an error after the handler has returned.
    #[wasm_bindgen(js_name = "removeAndKeepContent")]
    pub fn remove_and_keep_content(&self) -> Result<(), JsValue> {
        self.with(DetachedElement::remove_and_keep_content)
    }
}
