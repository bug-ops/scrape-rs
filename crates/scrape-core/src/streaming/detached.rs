//! An owned copy of a streaming element.
//!
//! A [`StreamingElement`](super::StreamingElement) borrows from the rewriter and cannot be handed
//! to a callback of another language. The callback edits a [`DetachedElement`] instead, and the
//! recorded edits are applied to the element afterwards.

use lol_html::errors::AttributeNameError;

use super::{ContentType, StreamingFailure};
use crate::{Error, Result};

/// Where new content goes relative to the element.
#[derive(Debug, Clone, Copy)]
pub(super) enum Placement {
    Before,
    After,
    Prepend,
    Append,
    InnerContent,
    Replace,
}

/// One recorded change.
#[derive(Debug)]
pub(super) enum Edit {
    SetAttribute { name: String, value: String },
    RemoveAttribute(String),
    Insert { placement: Placement, content: String, content_type: ContentType },
    Remove,
    RemoveAndKeepContent,
}

/// A copy of a streaming element that owns its data and records the edits made to it.
///
/// Created by [`StreamingElement::detach`](super::StreamingElement::detach) and given back with
/// [`StreamingElement::apply`](super::StreamingElement::apply). Reads reflect earlier edits of
/// the attributes. The methods have the names and meaning of those of
/// [`StreamingElement`](super::StreamingElement).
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
/// streaming.on_element("a", |element| {
///     let mut copy = element.detach();
///     copy.set_attribute("rel", "noopener")?;
///     assert_eq!(copy.get_attribute("rel").as_deref(), Some("noopener"));
///     element.apply(copy)
/// })?;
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
///
/// The applied edits need the end tag of the element as direct ones do, see
/// [elements without an end tag](super::StreamingElement#elements-without-an-end-tag).
#[derive(Debug)]
pub struct DetachedElement {
    tag_name: String,
    attributes: Vec<(String, String)>,
    edits: Vec<Edit>,
}

impl DetachedElement {
    pub(super) fn new(tag_name: String, attributes: Vec<(String, String)>) -> Self {
        Self { tag_name, attributes, edits: Vec::new() }
    }

    pub(super) fn into_edits(self) -> Vec<Edit> {
        self.edits
    }

    /// Returns the tag name of the element.
    #[must_use]
    pub fn tag_name(&self) -> String {
        self.tag_name.clone()
    }

    /// Checks if the element has the attribute, matching the name without case.
    #[must_use]
    pub fn has_attribute(&self, name: &str) -> bool {
        self.position(name).is_some()
    }

    /// Returns the value of the attribute, with character references decoded.
    #[must_use]
    pub fn get_attribute(&self, name: &str) -> Option<String> {
        self.position(name).map(|index| self.attributes[index].1.clone())
    }

    /// Returns the `(name, value)` pairs, in source order followed by added attributes.
    pub fn attributes(&self) -> impl Iterator<Item = (String, String)> + '_ {
        self.attributes.iter().cloned()
    }

    /// Sets an attribute; `value` is plain text and is escaped in the output.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Streaming`] if the attribute name is invalid. A name that cannot be
    /// written in the encoding of the document is reported by
    /// [`StreamingElement::apply`](super::StreamingElement::apply) instead.
    pub fn set_attribute(&mut self, name: &str, value: &str) -> Result<()> {
        check_name(name)
            .map_err(|error| Error::Streaming(StreamingFailure::attribute_name(error)))?;
        match self.position(name) {
            Some(index) => value.clone_into(&mut self.attributes[index].1),
            None => self.attributes.push((name.to_ascii_lowercase(), value.to_owned())),
        }
        self.edits.push(Edit::SetAttribute { name: name.to_owned(), value: value.to_owned() });
        Ok(())
    }

    /// Removes an attribute; does nothing if it does not exist.
    pub fn remove_attribute(&mut self, name: &str) {
        if self.position(name).is_some() {
            self.attributes.retain(|(existing, _)| !existing.eq_ignore_ascii_case(name));
            self.edits.push(Edit::RemoveAttribute(name.to_owned()));
        }
    }

    /// Inserts content before the element.
    pub fn before(&mut self, content: &str, content_type: ContentType) {
        self.insert(Placement::Before, content, content_type);
    }

    /// Inserts content after the element.
    pub fn after(&mut self, content: &str, content_type: ContentType) {
        self.insert(Placement::After, content, content_type);
    }

    /// Prepends content as the first child of the element.
    pub fn prepend(&mut self, content: &str, content_type: ContentType) {
        self.insert(Placement::Prepend, content, content_type);
    }

    /// Appends content as the last child of the element.
    pub fn append(&mut self, content: &str, content_type: ContentType) {
        self.insert(Placement::Append, content, content_type);
    }

    /// Replaces the children of the element with the content.
    pub fn set_inner_content(&mut self, content: &str, content_type: ContentType) {
        self.insert(Placement::InnerContent, content, content_type);
    }

    /// Replaces the element with the content.
    pub fn replace(&mut self, content: &str, content_type: ContentType) {
        self.insert(Placement::Replace, content, content_type);
    }

    /// Removes the element and its content.
    pub fn remove(&mut self) {
        self.edits.push(Edit::Remove);
    }

    /// Removes the element but keeps its content.
    pub fn remove_and_keep_content(&mut self) {
        self.edits.push(Edit::RemoveAndKeepContent);
    }

    fn insert(&mut self, placement: Placement, content: &str, content_type: ContentType) {
        self.edits.push(Edit::Insert { placement, content: content.to_owned(), content_type });
    }

    fn position(&self, name: &str) -> Option<usize> {
        check_name(name).ok()?;
        self.attributes.iter().position(|(existing, _)| existing.eq_ignore_ascii_case(name))
    }
}

/// The rule of `lol_html` for attribute names, applied when the edit is recorded rather than when
/// it is applied.
fn check_name(name: &str) -> std::result::Result<(), AttributeNameError> {
    if name.is_empty() {
        return Err(AttributeNameError::Empty);
    }
    name.chars()
        .find(|c| matches!(c, ' ' | '\n' | '\r' | '\t' | '\x0C' | '/' | '>' | '='))
        .map_or(Ok(()), |c| Err(AttributeNameError::ForbiddenCharacter(c)))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::StreamingSoup;

    #[test]
    fn test_attribute_names_are_rejected_as_by_the_element() {
        let names = ["", "a b", "a\tb", "a/b", "a>b", "a=b", "data-x", "Ünï", "a\"b", "<a", "\0"];
        let direct = Arc::new(Mutex::new(Vec::new()));
        let detached = Arc::new(Mutex::new(Vec::new()));
        let (direct_log, detached_log) = (Arc::clone(&direct), Arc::clone(&detached));
        let mut streaming = StreamingSoup::new();
        streaming
            .on_element("p", move |element| {
                for name in names {
                    detached_log
                        .lock()
                        .unwrap()
                        .push(element.detach().set_attribute(name, "v").is_ok());
                    direct_log.lock().unwrap().push(element.set_attribute(name, "v").is_ok());
                }
                Ok(())
            })
            .unwrap();
        let mut processor = streaming.start();

        processor.write(b"<p></p>").unwrap();

        assert_eq!(*detached.lock().unwrap(), *direct.lock().unwrap());
    }

    #[test]
    fn test_reads_follow_edits_without_case() {
        let mut element = DetachedElement::new(
            "a".to_owned(),
            vec![("href".to_owned(), "/x".to_owned()), ("href".to_owned(), "/y".to_owned())],
        );

        element.set_attribute("HREF", "/z").unwrap();
        assert_eq!(element.get_attribute("Href").as_deref(), Some("/z"));

        element.remove_attribute("hRef");
        assert!(!element.has_attribute("href"));
        assert_eq!(element.attributes().count(), 0);
    }
}
