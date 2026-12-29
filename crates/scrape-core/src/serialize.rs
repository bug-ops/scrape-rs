//! HTML serialization utilities.
//!
//! This module provides functions for serializing DOM nodes back to HTML
//! and extracting text content. These functions are used by all bindings
//! (Python, Node.js, WASM) to implement `inner_html`, `outer_html`, and `text`
//! properties.

use crate::{
    Document, Namespace, NodeId, NodeKind, Tag,
    query::TextNodesIter,
    utils::{escape_attr, escape_text, is_void_element},
};

/// Serializes a DOM node and its subtree to HTML.
///
/// Serializes an element, its attributes, and all descendant nodes to an HTML string. The output
/// is appended to the provided buffer. The traversal does not recurse, so any depth the parser
/// accepts can be serialized.
///
/// # Serialization Rules
///
/// - **Elements**: Serialized as `<name attrs>children</name>` or `<name attrs>` for void elements
/// - **Text nodes**: Content is HTML-escaped using [`escape_text`], except inside the HTML elements
///   `script`, `style`, `xmp`, `iframe`, `noembed`, `noframes`, `plaintext` and `noscript`, whose
///   text the parser does not decode and which is therefore written as it is
/// - **Comments**: Serialized as `<!--content-->`
/// - **Attributes**: Values are HTML-escaped using [`escape_attr`]
///
/// # Examples
///
/// ```rust
/// use scrape_core::{Soup, serialize::serialize_node};
///
/// let soup = Soup::parse("<div class=\"test\"><span>Hello</span></div>");
/// let doc = soup.document();
/// let div_id = soup.find("div").unwrap().unwrap().node_id();
///
/// let mut html = String::new();
/// serialize_node(doc, div_id, &mut html);
/// assert!(html.contains("<div"));
/// assert!(html.contains("</div>"));
/// ```
pub fn serialize_node(doc: &Document, id: NodeId, buf: &mut String) {
    let mut current = id;
    // Template contents are detached from their element, so the way back is remembered here.
    let mut templates: Vec<(NodeId, NodeId)> = Vec::new();
    loop {
        if let Some((holder, child)) = write_start(doc, current, buf) {
            if holder != current {
                templates.push((holder, current));
            }
            current = child;
            continue;
        }
        loop {
            write_end(doc, current, buf);
            if current == id {
                return;
            }
            if let Some(next) = doc.next_sibling(current) {
                current = next;
                break;
            }
            let Some(parent) = doc.parent(current) else { return };
            current = match templates.last() {
                Some(&(holder, template)) if holder == parent => {
                    templates.pop();
                    template
                }
                _ => parent,
            };
        }
    }
}

/// Serializes only the children of a node to HTML (inner HTML).
///
/// This is equivalent to calling [`serialize_node`] on each child and
/// concatenating the results. The contents of a `template` element count as its children.
///
/// # Examples
///
/// ```rust
/// use scrape_core::{Soup, serialize::serialize_inner_html};
///
/// let soup = Soup::parse("<div><span>A</span><span>B</span></div>");
/// let doc = soup.document();
/// let div_id = soup.find("div").unwrap().unwrap().node_id();
///
/// let mut html = String::new();
/// serialize_inner_html(doc, div_id, &mut html);
/// assert_eq!(html, "<span>A</span><span>B</span>");
/// ```
pub fn serialize_inner_html(doc: &Document, id: NodeId, buf: &mut String) {
    let mut child = doc.first_child(children_holder(doc, id));
    while let Some(child_id) = child {
        serialize_node(doc, child_id, buf);
        child = doc.next_sibling(child_id);
    }
}

/// The node whose children are serialized as the content of `id`.
fn children_holder(doc: &Document, id: NodeId) -> NodeId {
    doc.template_contents(id).unwrap_or(id)
}

/// Writes what precedes the content of `id`. Returns the first child, if there is one to write,
/// together with the node that holds it.
fn write_start(doc: &Document, id: NodeId, buf: &mut String) -> Option<(NodeId, NodeId)> {
    match &doc.get(id)?.kind {
        NodeKind::Element { name, namespace, attributes, .. } => {
            buf.push('<');
            buf.push_str(name);

            for (attr_name, attr_value) in attributes {
                buf.push(' ');
                buf.push_str(attr_name);
                buf.push_str("=\"");
                if *namespace == Namespace::Xml {
                    push_referencing_white_space(buf, &escape_attr(attr_value));
                } else {
                    buf.push_str(&escape_attr(attr_value));
                }
                buf.push('"');
            }

            buf.push('>');

            if is_void(*namespace, name) {
                return None;
            }
            let holder = children_holder(doc, id);
            doc.first_child(holder).map(|child| (holder, child))
        }
        NodeKind::Text { content } => {
            if doc.parent(id).is_some_and(|parent| holds_raw_text(doc, parent)) {
                buf.push_str(content);
            } else if content.contains('\r')
                && doc.parent(id).is_some_and(|parent| is_xml_element(doc, parent))
            {
                // XML reads a literal CR as a line end.
                buf.push_str(&escape_text(content).replace('\r', "&#13;"));
            } else {
                buf.push_str(&escape_text(content));
            }
            None
        }
        NodeKind::Comment { content } => {
            buf.push_str("<!--");
            buf.push_str(content);
            buf.push_str("-->");
            None
        }
    }
}

/// Appends an escaped XML attribute value. XML reads a literal tab, line feed or CR in a value as
/// a space, so they are written as references.
fn push_referencing_white_space(buf: &mut String, escaped: &str) {
    for c in escaped.chars() {
        match c {
            '\t' => buf.push_str("&#9;"),
            '\n' => buf.push_str("&#10;"),
            '\r' => buf.push_str("&#13;"),
            _ => buf.push(c),
        }
    }
}

fn is_xml_element(doc: &Document, id: NodeId) -> bool {
    matches!(
        doc.get(id).map(|node| &node.kind),
        Some(NodeKind::Element { namespace: Namespace::Xml, .. })
    )
}

/// Writes the end tag of `id`, if it is an element that has one.
fn write_end(doc: &Document, id: NodeId, buf: &mut String) {
    if let Some(NodeKind::Element { name, namespace, .. }) = doc.get(id).map(|node| &node.kind)
        && !is_void(*namespace, name)
    {
        buf.push_str("</");
        buf.push_str(name);
        buf.push('>');
    }
}

/// SVG and `MathML` elements that share a name with an HTML void element have content.
fn is_void(namespace: Namespace, name: &str) -> bool {
    namespace == Namespace::Html && is_void_element(name)
}

/// Whether the parser reads the content of `id` without decoding it. The same names inside SVG or
/// `MathML` are ordinary elements.
fn holds_raw_text(doc: &Document, id: NodeId) -> bool {
    doc.get(id).is_some_and(|node| {
        matches!(
            &node.kind,
            NodeKind::Element { name, namespace: Namespace::Html, .. }
                if matches!(
                    name.as_str(),
                    "script"
                        | "style"
                        | "xmp"
                        | "iframe"
                        | "noembed"
                        | "noframes"
                        | "plaintext"
                        | "noscript"
                )
        )
    })
}

/// Collects text content from a node and its descendants.
///
/// Appends the content of every text node of the subtree to the provided buffer, in document order.
/// Comments contribute nothing.
///
/// # Examples
///
/// ```rust
/// use scrape_core::{Soup, serialize::collect_text};
///
/// let soup = Soup::parse("<div>Hello <b>World</b>!</div>");
/// let doc = soup.document();
/// let div_id = soup.find("div").unwrap().unwrap().node_id();
///
/// let mut text = String::new();
/// collect_text(doc, div_id, &mut text);
/// assert_eq!(text, "Hello World!");
/// ```
pub fn collect_text(doc: &Document, id: NodeId, buf: &mut String) {
    TextNodesIter::new(doc, id).for_each(|text| buf.push_str(text));
}

/// Trait for types that can be serialized to HTML.
///
/// This trait provides a unified interface for HTML serialization operations.
/// It is implemented for [`Tag`] to enable consistent serialization across
/// the library and bindings.
///
/// # Design Rationale
///
/// The trait uses buffer-based methods (`_into` suffix) as the primitive
/// operations, with convenience methods that allocate and return `String`.
/// This enables zero-allocation usage in performance-critical paths while
/// providing ergonomic APIs for common use cases.
///
/// # Examples
///
/// ```rust
/// use scrape_core::{Soup, serialize::HtmlSerializer};
///
/// let soup = Soup::parse("<div><span>Hello</span></div>");
/// let div = soup.find("div").unwrap().unwrap();
///
/// // Convenience method (allocates)
/// let html = div.serialize_html();
/// assert!(html.contains("<span>"));
///
/// // Buffer method (no allocation if buffer has capacity)
/// let mut buf = String::with_capacity(100);
/// div.serialize_html_into(&mut buf);
/// assert_eq!(html, buf);
/// ```
pub trait HtmlSerializer {
    /// Serializes this node and its subtree to HTML.
    ///
    /// This is the outer HTML including the node's own tags.
    #[must_use]
    fn serialize_html(&self) -> String {
        let mut buf = String::new();
        self.serialize_html_into(&mut buf);
        buf
    }

    /// Serializes this node to HTML, appending to the provided buffer.
    fn serialize_html_into(&self, buf: &mut String);

    /// Serializes only the children of this node to HTML.
    ///
    /// This is the inner HTML excluding the node's own tags.
    #[must_use]
    fn serialize_inner(&self) -> String {
        let mut buf = String::new();
        self.serialize_inner_into(&mut buf);
        buf
    }

    /// Serializes children to HTML, appending to the provided buffer.
    fn serialize_inner_into(&self, buf: &mut String);

    /// Extracts text content from this node and its descendants.
    ///
    /// HTML tags are stripped; only text node content is included.
    #[must_use]
    fn extract_text(&self) -> String {
        let mut buf = String::new();
        self.extract_text_into(&mut buf);
        buf
    }

    /// Extracts text content, appending to the provided buffer.
    fn extract_text_into(&self, buf: &mut String);
}

impl HtmlSerializer for Tag<'_> {
    #[inline]
    fn serialize_html_into(&self, buf: &mut String) {
        serialize_node(self.document(), self.node_id(), buf);
    }

    #[inline]
    fn serialize_inner_into(&self, buf: &mut String) {
        serialize_inner_html(self.document(), self.node_id(), buf);
    }

    #[inline]
    fn extract_text_into(&self, buf: &mut String) {
        collect_text(self.document(), self.node_id(), buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Soup;

    #[test]
    fn test_serialize_node_element() {
        let soup = Soup::parse("<div>text</div>");
        let doc = soup.document();
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::new();
        serialize_node(doc, div.node_id(), &mut buf);
        assert_eq!(buf, "<div>text</div>");
    }

    #[test]
    fn test_serialize_node_with_attributes() {
        let soup = Soup::parse("<a href=\"/page\" class=\"link\">click</a>");
        let doc = soup.document();
        let a = soup.find("a").unwrap().unwrap();

        let mut buf = String::new();
        serialize_node(doc, a.node_id(), &mut buf);
        assert!(buf.contains("href=\"/page\""));
        assert!(buf.contains("class=\"link\""));
        assert!(buf.contains(">click</a>"));
    }

    #[test]
    fn test_serialize_node_escapes_attr() {
        let soup = Soup::parse("<div data-value=\"a &amp; b\">text</div>");
        let doc = soup.document();
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::new();
        serialize_node(doc, div.node_id(), &mut buf);
        assert!(buf.contains("data-value="));
    }

    #[test]
    fn test_serialize_node_void_element() {
        let soup = Soup::parse("<div><br><hr></div>");
        let doc = soup.document();
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::new();
        serialize_node(doc, div.node_id(), &mut buf);
        assert!(buf.contains("<br>"));
        assert!(buf.contains("<hr>"));
        assert!(!buf.contains("</br>"));
        assert!(!buf.contains("</hr>"));
    }

    #[test]
    fn test_serialize_node_nested() {
        let soup = Soup::parse("<div><span><b>deep</b></span></div>");
        let doc = soup.document();
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::new();
        serialize_node(doc, div.node_id(), &mut buf);
        assert_eq!(buf, "<div><span><b>deep</b></span></div>");
    }

    #[test]
    fn test_serialize_node_comment() {
        use crate::SoupConfig;

        let config = SoupConfig { include_comments: true, ..Default::default() };
        let soup = Soup::parse_with_config("<div>text<!-- comment -->more</div>", config).unwrap();
        let doc = soup.document();
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::new();
        serialize_node(doc, div.node_id(), &mut buf);
        assert!(buf.contains("<!-- comment -->"));
        assert!(buf.contains("text"));
        assert!(buf.contains("more"));
    }

    #[test]
    fn test_serialize_inner_html() {
        let soup = Soup::parse("<div><span>A</span><span>B</span></div>");
        let doc = soup.document();
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::new();
        serialize_inner_html(doc, div.node_id(), &mut buf);
        assert_eq!(buf, "<span>A</span><span>B</span>");
    }

    #[test]
    fn test_collect_text_simple() {
        let soup = Soup::parse("<div>Hello World</div>");
        let doc = soup.document();
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::new();
        collect_text(doc, div.node_id(), &mut buf);
        assert_eq!(buf, "Hello World");
    }

    #[test]
    fn test_collect_text_nested() {
        let soup = Soup::parse("<div>Hello <b>Bold</b> Text</div>");
        let doc = soup.document();
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::new();
        collect_text(doc, div.node_id(), &mut buf);
        assert_eq!(buf, "Hello Bold Text");
    }

    #[test]
    fn test_collect_text_skips_comments() {
        let soup = Soup::parse("<div>text<!-- comment -->more</div>");
        let doc = soup.document();
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::new();
        collect_text(doc, div.node_id(), &mut buf);
        assert_eq!(buf, "textmore");
    }

    #[test]
    fn test_collect_text_empty() {
        let soup = Soup::parse("<div></div>");
        let doc = soup.document();
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::new();
        collect_text(doc, div.node_id(), &mut buf);
        assert_eq!(buf, "");
    }

    #[test]
    fn test_html_serializer_serialize_html() {
        let soup = Soup::parse("<div class=\"test\"><span>Hi</span></div>");
        let div = soup.find("div").unwrap().unwrap();

        let html = div.serialize_html();
        assert!(html.starts_with("<div"));
        assert!(html.ends_with("</div>"));
        assert!(html.contains("<span>Hi</span>"));
    }

    #[test]
    fn test_html_serializer_serialize_inner() {
        let soup = Soup::parse("<div><span>A</span><span>B</span></div>");
        let div = soup.find("div").unwrap().unwrap();

        let inner = div.serialize_inner();
        assert_eq!(inner, "<span>A</span><span>B</span>");
    }

    #[test]
    fn test_html_serializer_extract_text() {
        let soup = Soup::parse("<div>Hello <b>World</b>!</div>");
        let div = soup.find("div").unwrap().unwrap();

        let text = div.extract_text();
        assert_eq!(text, "Hello World!");
    }

    #[test]
    fn test_html_serializer_buffer_reuse() {
        let soup = Soup::parse("<div>Test</div>");
        let div = soup.find("div").unwrap().unwrap();

        let mut buf = String::with_capacity(100);
        div.serialize_html_into(&mut buf);
        let cap1 = buf.capacity();

        buf.clear();
        div.serialize_html_into(&mut buf);
        let cap2 = buf.capacity();

        assert_eq!(cap1, cap2); // No reallocation
    }
}
