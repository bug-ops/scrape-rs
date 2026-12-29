//! Iterator over text nodes in a DOM subtree.

use crate::dom::{Document, Node, NodeId, NodeKind};

/// Iterator over text content within an element subtree.
///
/// Returns only text node content, skipping element tags and comments.
/// Iterates in depth-first order.
///
/// # Examples
///
/// ```rust
/// use scrape_core::Soup;
///
/// let soup = Soup::parse("<div>Hello <b>World</b>!</div>");
/// if let Ok(Some(div)) = soup.find("div") {
///     let texts: Vec<_> = div.text_nodes().collect();
///     assert_eq!(texts, vec!["Hello ", "World", "!"]);
/// }
/// ```
pub struct TextNodesIter<'a> {
    doc: &'a Document,
    root: NodeId,
    cursor: Option<NodeId>,
}

impl<'a> TextNodesIter<'a> {
    /// Creates a new text nodes iterator rooted at the given node.
    #[must_use]
    pub fn new(doc: &'a Document, root: NodeId) -> Self {
        Self { doc, root, cursor: Some(root) }
    }

    /// Returns the next text node with its id.
    pub(crate) fn next_node(&mut self) -> Option<(NodeId, &'a str)> {
        while let Some(id) = self.cursor {
            let node = self.doc.get(id)?;
            self.cursor = node.first_child.or_else(|| self.after(id, node));
            if let NodeKind::Text { content } = &node.kind {
                return Some((id, content.as_str()));
            }
        }
        None
    }

    /// The node that follows the whole subtree of `id` within the subtree of the root.
    fn after(&self, mut id: NodeId, mut node: &'a Node) -> Option<NodeId> {
        while id != self.root {
            if node.next_sibling.is_some() {
                return node.next_sibling;
            }
            id = node.parent?;
            node = self.doc.get(id)?;
        }
        None
    }
}

impl<'a> Iterator for TextNodesIter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_node().map(|(_, content)| content)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Soup, SoupConfig};

    #[test]
    fn test_text_nodes_single_text() {
        let soup = Soup::parse("<div>Hello</div>");
        let div = soup.find("div").unwrap().unwrap();
        let texts: Vec<_> = div.text_nodes().collect();
        assert_eq!(texts, vec!["Hello"]);
    }

    #[test]
    fn test_text_nodes_stay_inside_the_subtree() {
        let soup = Soup::parse("<div><p><b></b></p>a</div>b<p>c</p>");
        let div = soup.find("div").unwrap().unwrap();
        let texts: Vec<_> = div.text_nodes().collect();
        assert_eq!(texts, vec!["a"]);
    }

    #[test]
    fn test_text_nodes_nested() {
        let soup = Soup::parse("<div>Hello <b>World</b>!</div>");
        let div = soup.find("div").unwrap().unwrap();
        let texts: Vec<_> = div.text_nodes().collect();
        assert_eq!(texts, vec!["Hello ", "World", "!"]);
    }

    #[test]
    fn test_text_nodes_empty_element() {
        let soup = Soup::parse("<div></div>");
        let div = soup.find("div").unwrap().unwrap();
        assert!(div.text_nodes().next().is_none());
    }

    #[test]
    fn test_text_nodes_skips_comments() {
        let config = SoupConfig::builder().include_comments(true).build();
        let soup = Soup::parse_with_config("<div>A<!--comment-->B</div>", config).unwrap();
        let div = soup.find("div").unwrap().unwrap();
        let texts: Vec<_> = div.text_nodes().collect();
        assert_eq!(texts, vec!["A", "B"]);
    }

    #[test]
    fn test_text_nodes_deeply_nested() {
        let soup = Soup::parse("<div><p><span>A</span></p><p><span>B</span></p></div>");
        let div = soup.find("div").unwrap().unwrap();
        let texts: Vec<_> = div.text_nodes().collect();
        assert_eq!(texts, vec!["A", "B"]);
    }

    #[test]
    fn test_text_nodes_depth_first_order() {
        let soup = Soup::parse("<div>1<span>2<b>3</b>4</span>5</div>");
        let div = soup.find("div").unwrap().unwrap();
        let texts: Vec<_> = div.text_nodes().collect();
        assert_eq!(texts, vec!["1", "2", "3", "4", "5"]);
    }

    #[test]
    fn test_text_nodes_whitespace() {
        let config = SoupConfig::builder().preserve_whitespace(true).build();
        let soup = Soup::parse_with_config("<div>  A  </div>", config).unwrap();
        let div = soup.find("div").unwrap().unwrap();
        let texts: Vec<_> = div.text_nodes().collect();
        assert_eq!(texts.len(), 1);
        assert!(texts[0].contains("  A  "));
    }
}
