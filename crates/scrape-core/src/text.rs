//! Text extraction with a separator and per-piece stripping.
//!
//! A *piece* is a maximal run of sibling text nodes separated only by comments, so the result does
//! not depend on [`SoupConfig::include_comments`](crate::SoupConfig::include_comments). The nodes
//! are those [`Tag::text`](crate::Tag::text) reads.

use std::borrow::Cow;

use crate::{
    dom::{Document, NodeId},
    query::TextNodesIter,
};

/// How [`Tag::text_with`](crate::Tag::text_with) and [`Soup::text_with`](crate::Soup::text_with)
/// join text. The default joins pieces with nothing and keeps them as they are, like `text`.
///
/// # Examples
///
/// ```
/// use scrape_core::{Soup, TextOptions};
///
/// let soup = Soup::parse("<ul>\n <li> one <b>x</b></li>\n <li></li>\n</ul>");
/// let options = TextOptions::new().separator("|").strip(true);
///
/// assert_eq!(soup.text_with(&options), "one|x");
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextOptions<'a> {
    separator: &'a str,
    strip: bool,
}

impl<'a> TextOptions<'a> {
    /// Creates options with no separator and no stripping.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the text put between two pieces; none is added before the first or after the last.
    #[must_use]
    pub fn separator(mut self, separator: &'a str) -> Self {
        self.separator = separator;
        self
    }

    /// Removes leading and trailing Unicode whitespace from each piece, and skips the pieces
    /// that become empty.
    #[must_use]
    pub fn strip(mut self, strip: bool) -> Self {
        self.strip = strip;
        self
    }
}

/// Extracts the text of the subtree of `id`, in time linear in the subtree and the result.
pub fn extract(doc: &Document, id: NodeId, options: &TextOptions<'_>) -> String {
    let mut output = Output { text: String::new(), options: *options, started: false };
    let mut nodes = TextNodesIter::new(doc, id);
    let mut piece: Option<(NodeId, Cow<'_, str>)> = None;

    while let Some((node, content)) = nodes.next_node() {
        match &mut piece {
            Some((last, run)) if continues(doc, *last, node) => {
                run.to_mut().push_str(content);
                *last = node;
            }
            _ => {
                if let Some((_, run)) = piece.replace((node, Cow::Borrowed(content))) {
                    output.push(&run);
                }
            }
        }
    }
    if let Some((_, run)) = piece {
        output.push(&run);
    }
    output.text
}

/// Whether only comments stand between the sibling `previous` and `node`.
fn continues(doc: &Document, previous: NodeId, node: NodeId) -> bool {
    std::iter::successors(doc.prev_sibling(node), |&id| doc.prev_sibling(id))
        .find(|&id| !doc.get(id).is_some_and(|sibling| sibling.kind().is_comment()))
        == Some(previous)
}

struct Output<'a> {
    text: String,
    options: TextOptions<'a>,
    started: bool,
}

impl Output<'_> {
    fn push(&mut self, piece: &str) {
        let piece = if self.options.strip { piece.trim() } else { piece };
        if self.options.strip && piece.is_empty() {
            return;
        }
        if std::mem::replace(&mut self.started, true) {
            self.text.push_str(self.options.separator);
        }
        self.text.push_str(piece);
    }
}

#[cfg(test)]
mod tests {
    use crate::{Soup, SoupConfig, TextOptions};

    fn joined(html: &str, include_comments: bool, preserve_whitespace: bool) -> String {
        let config = SoupConfig::builder()
            .include_comments(include_comments)
            .preserve_whitespace(preserve_whitespace)
            .build();
        let soup = Soup::parse_with_config(html, config).unwrap();
        soup.text_with(&TextOptions::new().separator("|"))
    }

    #[test]
    fn test_comments_do_not_split_a_piece() {
        for html in [
            "<p>a<!--c-->b</p>",
            "<p>a<!--c--> <!--d-->b</p>",
            "<p><!--c-->a<b>x<!--d--></b><!--e-->y<!--f--></p>",
            "<p>a<!--c--><i></i><!--d-->b</p>",
        ] {
            for preserve in [false, true] {
                assert_eq!(
                    joined(html, true, preserve),
                    joined(html, false, preserve),
                    "{html} {preserve}"
                );
            }
        }
    }

    #[test]
    fn test_an_element_splits_pieces() {
        assert_eq!(joined("<p>a<br>b<i>c</i>d</p>", false, false), "a|b|c|d");
    }

    #[test]
    fn test_strip_removes_unicode_whitespace() {
        let soup = Soup::parse("<p>\u{a0}a\u{3000}<i>\u{a0}</i></p>");

        assert_eq!(soup.text_with(&TextOptions::new().separator("|").strip(true)), "a");
    }
}
