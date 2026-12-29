//! Views of the parts of a stream that no selector reaches: doctype, comments, the end of the
//! document and the switch to pass-through.
//!
//! Each view owns its data and records edits, which the parser applies after the handler
//! returns. A binding can therefore hand one to a callback of another language without a
//! detach step.

use std::sync::{Arc, Mutex, PoisonError};

use lol_html::{
    DocumentContentHandlers,
    errors::RewritingError,
    html_content::{BailOut, Comment, Doctype, DocumentEnd},
    send::SendHandlerTypes,
};

use super::ContentType;
use crate::{Error, Result};

/// Callback run for the doctype.
pub(super) type DoctypeFn = Box<dyn FnMut(&StreamingDoctype) -> Result<()> + Send>;
/// Callback run for each comment.
pub(super) type CommentFn = Box<dyn FnMut(&mut StreamingComment) -> Result<()> + Send>;
/// Callback run once at the end of the document.
pub(super) type DocumentEndFn = Box<dyn FnOnce(&mut StreamingDocumentEnd) -> Result<()> + Send>;
/// Callback run once at the switch to pass-through.
pub(super) type PassThroughFn = Box<dyn FnOnce(&mut StreamingPassThrough) -> Result<()> + Send>;

/// The doctype declaration of a streamed document. It cannot be edited.
///
/// # Examples
///
/// ```
/// use scrape_core::StreamingSoup;
///
/// let mut streaming = StreamingSoup::new();
/// streaming.on_doctype(|doctype| {
///     assert_eq!(doctype.name(), Some("html"));
///     Ok(())
/// });
///
/// let mut processor = streaming.start();
/// processor.write(b"<!DOCTYPE html>")?;
/// processor.end()?;
/// # Ok::<(), scrape_core::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct StreamingDoctype {
    name: Option<String>,
    public_id: Option<String>,
    system_id: Option<String>,
}

impl StreamingDoctype {
    /// The name, lowercased; `html` for a standard page.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The public identifier, if the declaration has one.
    #[must_use]
    pub fn public_id(&self) -> Option<&str> {
        self.public_id.as_deref()
    }

    /// The system identifier, if the declaration has one.
    #[must_use]
    pub fn system_id(&self) -> Option<&str> {
        self.system_id.as_deref()
    }
}

#[derive(Debug, Clone)]
enum CommentEdit {
    Remove,
    Replace { content: String, content_type: ContentType },
}

/// A comment of a streamed document. The last edit wins.
///
/// # Examples
///
/// ```
/// use scrape_core::StreamingSoup;
///
/// let mut streaming = StreamingSoup::new();
/// streaming.on_comment(|comment| {
///     if comment.text().starts_with("private") {
///         comment.remove();
///     }
///     Ok(())
/// });
/// ```
#[derive(Debug, Clone)]
pub struct StreamingComment {
    text: String,
    edit: Option<CommentEdit>,
}

impl StreamingComment {
    /// The text between `<!--` and `-->`, as written in the source.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Removes the comment from the output.
    pub fn remove(&mut self) {
        self.edit = Some(CommentEdit::Remove);
    }

    /// Replaces the whole comment, delimiters included, with `content`.
    ///
    /// [`ContentType::Text`] is escaped; [`ContentType::Html`] is written as it is.
    pub fn replace(&mut self, content: &str, content_type: ContentType) {
        self.edit = Some(CommentEdit::Replace { content: content.to_owned(), content_type });
    }
}

/// The end of a streamed document, where content can be appended.
///
/// # Examples
///
/// ```
/// use scrape_core::{ContentType, StreamingSoup};
///
/// let mut streaming = StreamingSoup::new();
/// streaming.on_document_end(|end| {
///     end.append("<!-- processed -->", ContentType::Html);
///     Ok(())
/// });
/// ```
#[derive(Debug, Clone, Default)]
pub struct StreamingDocumentEnd {
    appended: Vec<(String, ContentType)>,
}

impl StreamingDocumentEnd {
    /// Appends `content` after everything the input produced, after earlier appends.
    ///
    /// [`ContentType::Text`] is escaped; [`ContentType::Html`] is written as it is.
    pub fn append(&mut self, content: &str, content_type: ContentType) {
        self.appended.push((content.to_owned(), content_type));
    }
}

/// The switch of a stream to [pass-through](crate::streaming::MemoryLimitAction::PassThrough),
/// where content can be appended. See
/// [`on_pass_through`](crate::StreamingSoup::on_pass_through).
///
/// # Examples
///
/// ```
/// use scrape_core::{ContentType, StreamingSoup};
///
/// let mut streaming = StreamingSoup::new();
/// streaming.on_pass_through(|pass| {
///     pass.append("<!-- not rewritten from here -->", ContentType::Html);
///     Ok(())
/// });
/// ```
#[derive(Debug, Clone, Default)]
pub struct StreamingPassThrough {
    appended: Vec<(String, ContentType)>,
}

impl StreamingPassThrough {
    /// Writes `content` after all rewritten output and before the first unchanged byte, after
    /// earlier appends.
    ///
    /// [`ContentType::Text`] is escaped; [`ContentType::Html`] is written as it is.
    ///
    /// The switch can fall inside a comment, a tag or raw text such as a script, so appended
    /// content is not guaranteed to be read as markup, and a marker such as `<!-- cut -->` can
    /// end a comment early and expose its content. To be certain, use the handler only as a
    /// signal and append nothing.
    ///
    /// Never append untrusted data: escaping does not make it safe there, and inside a script
    /// [`ContentType::Text`] runs as code.
    pub fn append(&mut self, content: &str, content_type: ContentType) {
        self.appended.push((content.to_owned(), content_type));
    }
}

/// The bail-out hook of the rewriter, which runs the pass-through handlers in registration order.
///
/// The hook cannot fail, so the error of a handler is left in `failure`, and nothing is appended.
pub(super) fn pass_through_hook(
    mut handlers: Vec<PassThroughFn>,
    failure: Arc<Mutex<Option<Error>>>,
) -> impl FnMut(&RewritingError, &mut BailOut<'_>) + Send + 'static {
    move |_, bail_out| {
        let mut view = StreamingPassThrough::default();
        let mut handlers = std::mem::take(&mut handlers).into_iter();
        match handlers.try_for_each(|handler| handler(&mut view)) {
            Ok(()) => {
                for (content, content_type) in view.appended {
                    bail_out.append(&content, content_type.into());
                }
            }
            Err(error) => {
                *failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
            }
        }
    }
}

/// The registered document-level handlers, each kind run in registration order.
#[derive(Default)]
pub(super) struct DocumentHandlers {
    pub(super) doctype: Vec<DoctypeFn>,
    pub(super) comment: Vec<CommentFn>,
    pub(super) end: Vec<DocumentEndFn>,
}

impl DocumentHandlers {
    /// Converts the handlers for the rewriter. All handlers of one kind go into one callback,
    /// because `lol_html` runs end handlers in reverse order and gives each comment handler its
    /// own copy of the edits.
    pub(super) fn into_content_handlers(
        self,
    ) -> Option<DocumentContentHandlers<'static, SendHandlerTypes>> {
        let Self { mut doctype, mut comment, end } = self;
        if doctype.is_empty() && comment.is_empty() && end.is_empty() {
            return None;
        }

        let mut handlers = DocumentContentHandlers::default();
        if !doctype.is_empty() {
            handlers = handlers.doctype(move |token: &mut Doctype<'_>| {
                let view = StreamingDoctype {
                    name: token.name(),
                    public_id: token.public_id(),
                    system_id: token.system_id(),
                };
                for handler in &mut doctype {
                    handler(&view)?;
                }
                Ok(())
            });
        }
        if !comment.is_empty() {
            handlers = handlers.comments(move |token: &mut Comment<'_>| {
                let mut view = StreamingComment { text: token.text(), edit: None };
                for handler in &mut comment {
                    handler(&mut view)?;
                }
                match view.edit {
                    Some(CommentEdit::Remove) => token.remove(),
                    Some(CommentEdit::Replace { content, content_type }) => {
                        token.replace(&content, content_type.into());
                    }
                    None => {}
                }
                Ok(())
            });
        }
        if !end.is_empty() {
            handlers = handlers.end(move |token: &mut DocumentEnd<'_>| {
                let mut view = StreamingDocumentEnd::default();
                for handler in end {
                    handler(&mut view)?;
                }
                for (content, content_type) in view.appended {
                    token.append(&content, content_type.into());
                }
                Ok(())
            });
        }
        Some(handlers)
    }
}
