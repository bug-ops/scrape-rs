//! DOM node types and identifiers.

use std::{fmt, num::NonZeroU32};

use super::{attributes::Attributes, tag_id::TagId};

/// A node ID in the DOM tree.
///
/// This is an opaque handle to a node in the document.
/// It is four bytes long, and so is `Option<NodeId>`. A document therefore holds fewer than
/// `u32::MAX` nodes besides one; parsing more panics, as a `Vec` does when its capacity
/// overflows.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(NonZeroU32);

impl NodeId {
    /// Creates the id of the node at `index` in the arena.
    #[must_use]
    #[expect(clippy::expect_used, reason = "documented limit of the arena, like capacity overflow")]
    pub(crate) fn new(index: usize) -> Self {
        let id = u32::try_from(index).ok().and_then(|index| NonZeroU32::MIN.checked_add(index));
        Self(id.expect("a document holds at most u32::MAX nodes"))
    }

    /// Returns the position of the node in the arena.
    #[must_use]
    pub(crate) const fn index(self) -> usize {
        (self.0.get() - 1) as usize
    }
}

impl fmt::Debug for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("NodeId").field(&self.index()).finish()
    }
}

/// The namespace of an element, which decides how its content is parsed and serialized.
///
/// HTML places every element in one of the first three: inline `<svg>` and `<math>` switch the
/// namespace of their subtree. Every element of an XML document is in [`Xml`](Self::Xml).
///
/// # Examples
///
/// ```
/// use std::assert_matches;
///
/// use scrape_core::{Namespace, NodeKind, Soup};
///
/// let soup = Soup::parse("<svg><circle></circle></svg>");
/// let circle = soup.find("circle")?.expect("the input has a circle");
/// let node = soup.document().get(circle.node_id()).expect("the tag belongs to the document");
///
/// assert_matches!(node.kind(), NodeKind::Element { namespace: Namespace::Svg, .. });
/// # Ok::<(), scrape_core::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Namespace {
    /// An HTML element.
    Html,
    /// An element of inline SVG.
    Svg,
    /// An element of inline `MathML`.
    MathMl,
    /// An element of a document parsed as XML; its names are kept as written.
    Xml,
}

/// Types of nodes in the DOM tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    /// Element node (e.g., `<div>`, `<span>`).
    Element {
        /// Interned tag identifier for fast comparison.
        tag_id: TagId,
        /// Tag name: lowercase in HTML, as written in XML and foreign content.
        name: String,
        /// Namespace the element belongs to.
        namespace: Namespace,
        /// Element attributes, in source order.
        attributes: Attributes,
    },
    /// Text node.
    Text {
        /// Text content.
        content: String,
    },
    /// Comment node.
    Comment {
        /// Comment content.
        content: String,
    },
}

impl NodeKind {
    /// Returns the tag ID if this is an element node.
    #[inline]
    #[must_use]
    pub fn tag_id(&self) -> Option<TagId> {
        match self {
            Self::Element { tag_id, .. } => Some(*tag_id),
            _ => None,
        }
    }

    /// Returns the tag name if this is an element node.
    #[must_use]
    pub fn tag_name(&self) -> Option<&str> {
        match self {
            Self::Element { name, .. } => Some(name),
            _ => None,
        }
    }

    /// Returns the attributes if this is an element node.
    #[must_use]
    pub fn attributes(&self) -> Option<&Attributes> {
        match self {
            Self::Element { attributes, .. } => Some(attributes),
            _ => None,
        }
    }

    /// Looks up an attribute by a name that a caller wrote: names of HTML elements are ASCII
    /// case-insensitive, those of SVG, `MathML` and XML elements are not.
    #[must_use]
    pub(crate) fn attribute(&self, name: &str) -> Option<&str> {
        let Self::Element { namespace, attributes, .. } = self else { return None };
        if *namespace == Namespace::Html && name.bytes().any(|byte| byte.is_ascii_uppercase()) {
            attributes.get(&name.to_ascii_lowercase())
        } else {
            attributes.get(name)
        }
    }

    /// Returns true if this element has the given tag ID (fast path).
    #[inline]
    #[must_use]
    pub fn is_tag(&self, tag_id: TagId) -> bool {
        match self {
            Self::Element { tag_id: id, .. } => *id == tag_id,
            _ => false,
        }
    }

    /// Returns the text content if this is a text node.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text { content } => Some(content),
            _ => None,
        }
    }

    /// Returns the comment content if this is a comment node.
    #[must_use]
    pub fn as_comment(&self) -> Option<&str> {
        match self {
            Self::Comment { content } => Some(content),
            _ => None,
        }
    }

    /// Returns `true` if this is an element node.
    #[must_use]
    pub const fn is_element(&self) -> bool {
        matches!(self, Self::Element { .. })
    }

    /// Returns `true` if this is a text node.
    #[must_use]
    pub const fn is_text(&self) -> bool {
        matches!(self, Self::Text { .. })
    }

    /// Returns `true` if this is a comment node.
    #[must_use]
    pub const fn is_comment(&self) -> bool {
        matches!(self, Self::Comment { .. })
    }
}

/// A node in the DOM tree.
///
/// Nodes are linked via `first_child`/`last_child` for parent-child relationships
/// and `prev_sibling`/`next_sibling` for sibling relationships. This linked structure
/// eliminates per-node `Vec` allocations and enables O(1) append operations.
#[derive(Debug, Clone)]
pub struct Node {
    /// The kind of node (element, text, or comment).
    pub(crate) kind: NodeKind,
    /// Parent node, if any.
    pub(crate) parent: Option<NodeId>,
    /// First child node.
    pub(crate) first_child: Option<NodeId>,
    /// Last child node.
    pub(crate) last_child: Option<NodeId>,
    /// Previous sibling.
    pub(crate) prev_sibling: Option<NodeId>,
    /// Next sibling.
    pub(crate) next_sibling: Option<NodeId>,
}

impl Node {
    /// Returns what this node is (element, text, or comment).
    ///
    /// Tree links are navigated through the owning document, which keeps them consistent.
    ///
    /// # Examples
    ///
    /// ```
    /// use scrape_core::Soup;
    ///
    /// let soup = Soup::parse("<p>hi</p>");
    /// let p = soup.find("p").unwrap().unwrap();
    /// let node = soup.document().get(p.node_id()).unwrap();
    /// assert_eq!(node.kind().tag_name(), Some("p"));
    /// ```
    #[inline]
    #[must_use]
    pub const fn kind(&self) -> &NodeKind {
        &self.kind
    }

    /// Creates a new element node.
    #[must_use]
    pub(crate) fn element(
        namespace: Namespace,
        name: impl Into<String>,
        attributes: Attributes,
    ) -> Self {
        let name = name.into();
        let tag_id = TagId::from_name(&name);
        Self {
            kind: NodeKind::Element { tag_id, name, namespace, attributes },
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
        }
    }

    /// Creates a new text node.
    #[must_use]
    pub(crate) fn text(content: impl Into<String>) -> Self {
        Self {
            kind: NodeKind::Text { content: content.into() },
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
        }
    }

    /// Creates a new comment node.
    #[must_use]
    pub(crate) fn comment(content: impl Into<String>) -> Self {
        Self {
            kind: NodeKind::Comment { content: content.into() },
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_id_equality() {
        let id1 = NodeId::new(42);
        let id2 = NodeId::new(42);
        let id3 = NodeId::new(43);
        assert_eq!(id1, id2);
        assert_ne!(id1, id3);
    }

    #[test]
    fn node_kind_element() {
        let kind = NodeKind::Element {
            tag_id: TagId::Div,
            name: "div".into(),
            namespace: Namespace::Html,
            attributes: Attributes::default(),
        };
        assert!(kind.is_element());
        assert!(!kind.is_text());
        assert!(!kind.is_comment());
        assert_eq!(kind.tag_name(), Some("div"));
        assert_eq!(kind.tag_id(), Some(TagId::Div));
    }

    #[test]
    fn node_kind_text() {
        let kind = NodeKind::Text { content: "Hello".into() };
        assert!(!kind.is_element());
        assert!(kind.is_text());
        assert!(!kind.is_comment());
        assert_eq!(kind.as_text(), Some("Hello"));
    }

    #[test]
    fn node_kind_comment() {
        let kind = NodeKind::Comment { content: "A comment".into() };
        assert!(!kind.is_element());
        assert!(!kind.is_text());
        assert!(kind.is_comment());
        assert_eq!(kind.as_comment(), Some("A comment"));
    }

    #[test]
    fn node_element_constructor() {
        let node = Node::element(Namespace::Html, "div", Attributes::default());
        assert!(node.kind.is_element());
        assert!(node.parent.is_none());
        assert!(node.first_child.is_none());
        assert!(node.last_child.is_none());
        assert!(node.prev_sibling.is_none());
        assert!(node.next_sibling.is_none());
    }

    #[test]
    fn node_text_constructor() {
        let node = Node::text("Hello");
        assert!(node.kind.is_text());
        assert_eq!(node.kind.as_text(), Some("Hello"));
    }

    #[test]
    fn node_comment_constructor() {
        let node = Node::comment("A comment");
        assert!(node.kind.is_comment());
        assert_eq!(node.kind.as_comment(), Some("A comment"));
    }
}
