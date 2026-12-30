//! Streaming element wrapper for `lol_html` Element.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{
    StreamingFailure, attribute_value,
    detached::{DetachedElement, Edit, Placement},
};
use crate::{Error, Result};

/// Content type for element manipulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentType {
    /// Plain text content (will be escaped).
    Text,
    /// HTML content (will not be escaped).
    Html,
}

impl From<ContentType> for lol_html::html_content::ContentType {
    fn from(content_type: ContentType) -> Self {
        match content_type {
            ContentType::Text => Self::Text,
            ContentType::Html => Self::Html,
        }
    }
}

/// The names of the elements with an edit that still waits for their own end tag, innermost last.
#[derive(Debug, Clone, Default)]
pub(super) struct PendingEndTags(Arc<Mutex<Vec<String>>>);

impl PendingEndTags {
    fn lock(&self) -> MutexGuard<'_, Vec<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Fails if an edited element never got its end tag, naming the innermost one.
    pub(super) fn check(&self) -> Result<()> {
        self.lock()
            .last()
            .map_or(Ok(()), |tag_name| Err(Error::MissingEndTag { tag_name: tag_name.clone() }))
    }
}

/// Wrapper around `lol_html`'s Element type providing safe, ergonomic API.
///
/// This type wraps `lol_html`'s `Element` to provide a stable API that is
/// independent of upstream changes in `lol_html`.
///
/// # Elements without an end tag
///
/// The stream does not infer optional end tags. A non-void element written without its own, such
/// as `<p>x` or an `<li>` followed by the next one, stays open until the end tag of an enclosing
/// element closes it or the input ends, so everything up to there counts as its content.
///
/// [`append`](Self::append), [`after`](Self::after),
/// [`set_inner_content`](Self::set_inner_content), [`replace`](Self::replace),
/// [`remove`](Self::remove) and [`remove_and_keep_content`](Self::remove_and_keep_content) need
/// the end tag of the element. If it has none, the stream fails with
/// [`Error::MissingEndTag`]: the [`write`](crate::StreamingSoup::write) that reads an enclosing
/// end tag returns it, or [`end`](crate::StreamingSoup::end) does if the input ends first.
/// Discard the output of such a stream, which is incomplete.
///
/// [`before`](Self::before), [`prepend`](Self::prepend) and attribute edits need no end tag. Void
/// elements such as `<br>` and `<img>` and self-closing SVG and `MathML` elements have no content,
/// so every edit of them works.
///
/// Only the names of the tags are compared. An element that HTML closed before its literal end tag
/// is not detected: a browser ends the paragraph of `<p>x<div>keep</div></p>z` at `<div>`, yet
/// removing `p` removes the `div` too, without an error.
///
/// ```
/// use scrape_core::{Error, StreamingSoup};
///
/// let mut streaming = StreamingSoup::new();
/// streaming.on_element("li", |el| {
///     el.remove();
///     Ok(())
/// })?;
///
/// let error = streaming.start().write(b"<ul><li>a<li>b</ul>").unwrap_err();
/// assert!(matches!(error, Error::MissingEndTag { tag_name } if tag_name == "li"));
/// # Ok::<(), scrape_core::Error>(())
/// ```
pub struct StreamingElement<'r, 's, 'e> {
    inner: &'e mut lol_html::send::Element<'r, 's>,
    pending_end_tags: &'e PendingEndTags,
    /// Whether an edit of this element already waits for its end tag.
    awaits_end_tag: bool,
}

impl<'r, 's, 'e> StreamingElement<'r, 's, 'e> {
    /// Creates a new `StreamingElement` from a mutable reference to `lol_html`'s Element.
    #[must_use]
    pub(super) fn new(
        element: &'e mut lol_html::send::Element<'r, 's>,
        pending_end_tags: &'e PendingEndTags,
    ) -> Self {
        Self { inner: element, pending_end_tags, awaits_end_tag: false }
    }

    /// Makes the stream fail unless the element is closed by an end tag of its own name.
    ///
    /// An element without content has no end tag handlers and is left alone.
    fn require_end_tag(&mut self) {
        if self.awaits_end_tag {
            return;
        }
        let tag_name = self.inner.tag_name();
        let Some(end_tag_handlers) = self.inner.end_tag_handlers() else {
            return;
        };
        self.awaits_end_tag = true;
        self.pending_end_tags.lock().push(tag_name.clone());
        let pending_end_tags = self.pending_end_tags.clone();
        end_tag_handlers.push(Box::new(move |end_tag| {
            // Handlers run innermost first, so the last name is the one of this element.
            pending_end_tags.lock().pop();
            // `lol_html` also runs this on the end tag of an ancestor that closes the element.
            if end_tag.name() == tag_name {
                Ok(())
            } else {
                Err(Error::MissingEndTag { tag_name }.into())
            }
        }));
    }

    /// Returns an owned copy of this element that records the edits made to it.
    ///
    /// Give it back with [`apply`](Self::apply); see [`DetachedElement`] for an example.
    #[must_use]
    pub fn detach(&self) -> DetachedElement {
        DetachedElement::new(self.tag_name(), self.attributes().collect())
    }

    /// Applies the edits of a detached copy to this element, in the order they were made.
    ///
    /// The result equals calling the same methods on this element directly.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Streaming`] if an attribute name cannot be written in the encoding of
    /// the document. Edits before that one stay applied.
    pub fn apply(&mut self, detached: DetachedElement) -> Result<()> {
        for edit in detached.into_edits() {
            match edit {
                Edit::SetAttribute { name, value } => self.set_attribute(&name, &value)?,
                Edit::RemoveAttribute(name) => self.remove_attribute(&name),
                Edit::Insert { placement, content, content_type } => match placement {
                    Placement::Before => self.before(&content, content_type),
                    Placement::After => self.after(&content, content_type),
                    Placement::Prepend => self.prepend(&content, content_type),
                    Placement::Append => self.append(&content, content_type),
                    Placement::InnerContent => self.set_inner_content(&content, content_type),
                    Placement::Replace => self.replace(&content, content_type),
                },
                Edit::Remove => self.remove(),
                Edit::RemoveAndKeepContent => self.remove_and_keep_content(),
            }
        }
        Ok(())
    }

    /// Returns the tag name of this element.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let name = element.tag_name();
    /// assert_eq!(name, "div");
    /// ```
    #[must_use]
    pub fn tag_name(&self) -> String {
        self.inner.tag_name()
    }

    /// Checks if this element has the specified attribute.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// if element.has_attribute("href") {
    ///     println!("Element has href");
    /// }
    /// ```
    #[must_use]
    pub fn has_attribute(&self, name: &str) -> bool {
        self.inner.has_attribute(name)
    }

    /// Gets the value of an attribute by name.
    ///
    /// Character references are decoded, so the value equals the one `Soup` reports for the same
    /// input: escape it before putting it into HTML. Returns `None` if the attribute does not
    /// exist.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// if let Some(href) = element.get_attribute("href") {
    ///     println!("Link target: {}", href);
    /// }
    /// ```
    #[must_use]
    pub fn get_attribute(&self, name: &str) -> Option<String> {
        self.inner.get_attribute(name).map(attribute_value::decode)
    }

    /// Returns an iterator over all attributes of this element.
    ///
    /// Each item is a tuple of (name, value), with character references in the value decoded:
    /// escape a value before putting it into HTML.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// for (name, value) in element.attributes() {
    ///     println!("{}={}", name, value);
    /// }
    /// ```
    pub fn attributes(&self) -> impl Iterator<Item = (String, String)> + '_ {
        self.inner
            .attributes()
            .iter()
            .map(|attr| (attr.name(), attribute_value::decode(attr.value())))
    }

    /// Sets an attribute on this element.
    ///
    /// If the attribute already exists, its value is updated. `value` is plain text: it is escaped
    /// in the output, and reading the attribute gives it back unchanged.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Streaming`] if the attribute name is invalid.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// element.set_attribute("class", "active")?;
    /// ```
    pub fn set_attribute(&mut self, name: &str, value: &str) -> Result<()> {
        self.inner
            .set_attribute(name, &attribute_value::encode(value))
            .map_err(|e| Error::Streaming(StreamingFailure::attribute_name(e)))?;
        Ok(())
    }

    /// Removes an attribute from this element.
    ///
    /// Does nothing if the attribute does not exist.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// element.remove_attribute("disabled");
    /// ```
    pub fn remove_attribute(&mut self, name: &str) {
        self.inner.remove_attribute(name);
    }

    /// Inserts content before this element.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// element.before("<p>Before</p>", ContentType::Html);
    /// ```
    pub fn before(&mut self, content: &str, content_type: ContentType) {
        self.inner.before(content, content_type.into());
    }

    /// Inserts content after this element.
    ///
    /// See [elements without an end tag](Self#elements-without-an-end-tag).
    ///
    /// # Examples
    ///
    /// ```ignore
    /// element.after("<p>After</p>", ContentType::Html);
    /// ```
    pub fn after(&mut self, content: &str, content_type: ContentType) {
        self.require_end_tag();
        self.inner.after(content, content_type.into());
    }

    /// Prepends content as the first child of this element.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// element.prepend("<span>First</span>", ContentType::Html);
    /// ```
    pub fn prepend(&mut self, content: &str, content_type: ContentType) {
        self.inner.prepend(content, content_type.into());
    }

    /// Appends content as the last child of this element.
    ///
    /// See [elements without an end tag](Self#elements-without-an-end-tag).
    ///
    /// # Examples
    ///
    /// ```ignore
    /// element.append("<span>Last</span>", ContentType::Html);
    /// ```
    pub fn append(&mut self, content: &str, content_type: ContentType) {
        self.require_end_tag();
        self.inner.append(content, content_type.into());
    }

    /// Sets the inner content of this element, replacing all children.
    ///
    /// See [elements without an end tag](Self#elements-without-an-end-tag).
    ///
    /// # Examples
    ///
    /// ```ignore
    /// element.set_inner_content("<p>New content</p>", ContentType::Html);
    /// ```
    pub fn set_inner_content(&mut self, content: &str, content_type: ContentType) {
        self.require_end_tag();
        self.inner.set_inner_content(content, content_type.into());
    }

    /// Replaces this element with the given content.
    ///
    /// See [elements without an end tag](Self#elements-without-an-end-tag).
    ///
    /// # Examples
    ///
    /// ```ignore
    /// element.replace("<div>Replacement</div>", ContentType::Html);
    /// ```
    pub fn replace(&mut self, content: &str, content_type: ContentType) {
        self.require_end_tag();
        self.inner.replace(content, content_type.into());
    }

    /// Removes this element from the document.
    ///
    /// See [elements without an end tag](Self#elements-without-an-end-tag).
    ///
    /// # Examples
    ///
    /// ```ignore
    /// element.remove();
    /// ```
    pub fn remove(&mut self) {
        self.require_end_tag();
        self.inner.remove();
    }

    /// Removes this element but keeps its content.
    ///
    /// This unwraps the element, leaving its children in place.
    ///
    /// See [elements without an end tag](Self#elements-without-an-end-tag).
    ///
    /// # Examples
    ///
    /// ```ignore
    /// // <div><span>text</span></div> becomes <span>text</span>
    /// element.remove_and_keep_content();
    /// ```
    pub fn remove_and_keep_content(&mut self) {
        self.require_end_tag();
        self.inner.remove_and_keep_content();
    }
}

/// The end tag of an element matched by
/// [`on_end_tag`](crate::StreamingSoup::on_end_tag), where content can be inserted.
///
/// Like [`StreamingComment`](super::StreamingComment) it owns its data, and the inserts are
/// applied after the handler returns. What they produce is undefined if another handler removes
/// or replaces the element.
///
/// # Examples
///
/// ```
/// use scrape_core::{ContentType, StreamingSoup};
///
/// let mut streaming = StreamingSoup::new();
/// streaming.on_end_tag("ul", |end| {
///     end.before("<li>last</li>", ContentType::Html);
///     Ok(())
/// })?;
/// # Ok::<(), scrape_core::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct StreamingEndTag {
    name: String,
    before: Vec<(String, ContentType)>,
    after: Vec<(String, ContentType)>,
}

impl StreamingEndTag {
    pub(super) const fn new(name: String) -> Self {
        Self { name, before: Vec::new(), after: Vec::new() }
    }

    pub(super) fn apply(self, end_tag: &mut lol_html::html_content::EndTag<'_>) {
        for (content, content_type) in self.before {
            end_tag.before(&content, content_type.into());
        }
        for (content, content_type) in self.after {
            end_tag.after(&content, content_type.into());
        }
    }

    /// The tag name, lowercased.
    #[must_use]
    pub fn tag_name(&self) -> &str {
        &self.name
    }

    /// Inserts `content` between the content of the element and its end tag, after earlier calls.
    ///
    /// [`ContentType::Text`] is escaped; [`ContentType::Html`] is written as it is.
    pub fn before(&mut self, content: &str, content_type: ContentType) {
        self.before.push((content.to_owned(), content_type));
    }

    /// Inserts `content` behind the end tag; a later call lands closer to the tag, as with
    /// [`StreamingElement::after`].
    ///
    /// [`ContentType::Text`] is escaped; [`ContentType::Html`] is written as it is.
    pub fn after(&mut self, content: &str, content_type: ContentType) {
        self.after.push((content.to_owned(), content_type));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_content_type() {
        assert_eq!(ContentType::Text, ContentType::Text);
        assert_eq!(ContentType::Html, ContentType::Html);
        assert_ne!(ContentType::Text, ContentType::Html);
    }
}
