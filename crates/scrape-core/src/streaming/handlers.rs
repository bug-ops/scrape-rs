//! Registered streaming handlers, stored until the rewriter is built.

use crate::{
    Result,
    streaming::{
        element::{StreamingElement, StreamingEndTag},
        selector::StreamingSelector,
    },
};

/// Callback run for each matched element.
pub type ElementFn = Box<dyn FnMut(&mut StreamingElement<'_, '_, '_>) -> Result<()> + Send>;
/// Callback run for each chunk of text inside a matched element.
pub type TextFn = Box<dyn FnMut(&str) -> Result<()> + Send>;
/// Callback run at the end tag of a matched element.
pub type EndTagFn = Box<dyn FnMut(&mut StreamingEndTag) -> Result<()> + Send>;

/// What a registered selector reacts to.
pub enum Handler {
    Element(ElementFn),
    Text(TextFn),
    EndTag(EndTagFn),
}

/// A handler together with the selector it was registered for.
pub type Registration = (StreamingSelector, Handler);
