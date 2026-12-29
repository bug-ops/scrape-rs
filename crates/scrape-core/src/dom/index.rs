//! Document indexing for fast element lookup.

use std::collections::{HashMap, HashSet, hash_map::Entry};

use super::NodeId;

/// The elements carrying one `id`, almost always a single one, which then needs no allocation.
#[derive(Debug, Clone)]
enum IdNodes {
    One(NodeId),
    Many(Vec<NodeId>),
}

/// Index for fast element lookup by ID and class.
#[derive(Debug, Default, Clone)]
pub struct DocumentIndex {
    by_id: HashMap<String, IdNodes>,
    by_class: HashMap<String, Vec<NodeId>>,
    /// Looking for the first `legend` while matching would rescan the siblings for every
    /// element inside it.
    first_legends: HashSet<NodeId>,
}

impl DocumentIndex {
    /// Records `node_id` under `id`, keeping duplicates in registration (document) order.
    pub(crate) fn register_id(&mut self, id: String, node_id: NodeId) {
        match self.by_id.entry(id) {
            Entry::Vacant(entry) => {
                entry.insert(IdNodes::One(node_id));
            }
            Entry::Occupied(mut entry) => match entry.get_mut() {
                IdNodes::One(first) => {
                    let nodes = vec![*first, node_id];
                    entry.insert(IdNodes::Many(nodes));
                }
                IdNodes::Many(nodes) => nodes.push(node_id),
            },
        }
    }

    /// Records `node_id` under every ASCII-whitespace-separated class token, once per token.
    pub(crate) fn register_classes(&mut self, classes: &str, node_id: NodeId) {
        for class in classes.split_ascii_whitespace() {
            if let Some(nodes) = self.by_class.get_mut(class) {
                if nodes.last() != Some(&node_id) {
                    nodes.push(node_id);
                }
            } else {
                self.by_class.insert(class.to_string(), vec![node_id]);
            }
        }
    }

    /// Records the first `legend` child of a `fieldset`.
    pub(crate) fn register_first_legend(&mut self, node_id: NodeId) {
        self.first_legends.insert(node_id);
    }

    /// Returns whether `node_id` is the first `legend` child of a `fieldset`.
    pub(crate) fn is_first_legend(&self, node_id: NodeId) -> bool {
        self.first_legends.contains(&node_id)
    }

    /// Returns the first element in document order with the given `id`.
    #[must_use]
    pub fn get_by_id(&self, id: &str) -> Option<NodeId> {
        self.get_all_by_id(id).first().copied()
    }

    /// Returns every element with the given `id`, in document order.
    pub(crate) fn get_all_by_id(&self, id: &str) -> &[NodeId] {
        self.by_id.get(id).map_or(&[], |nodes| match nodes {
            IdNodes::One(node) => std::slice::from_ref(node),
            IdNodes::Many(nodes) => nodes,
        })
    }

    /// Looks up elements by class.
    #[must_use]
    pub fn get_by_class(&self, class: &str) -> &[NodeId] {
        self.by_class.get(class).map_or(&[], Vec::as_slice)
    }

    /// Returns whether the index is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty() && self.by_class.is_empty()
    }

    /// Returns the number of indexed IDs.
    #[must_use]
    pub fn id_count(&self) -> usize {
        self.by_id.len()
    }

    /// Returns the number of indexed classes.
    #[must_use]
    pub fn class_count(&self) -> usize {
        self.by_class.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_index_register_id() {
        let mut index = DocumentIndex::default();
        let node1 = NodeId::new(1);
        let node2 = NodeId::new(2);

        index.register_id("main".to_string(), node1);
        assert_eq!(index.get_by_id("main"), Some(node1));

        index.register_id("main".to_string(), node2);
        index.register_id("main".to_string(), node2);
        assert_eq!(index.get_by_id("main"), Some(node1));
        assert_eq!(index.get_all_by_id("main"), [node1, node2, node2]);
    }

    #[test]
    fn test_index_register_classes() {
        let mut index = DocumentIndex::default();
        let node1 = NodeId::new(1);
        let node2 = NodeId::new(2);

        index.register_classes("foo bar", node1);
        index.register_classes("bar baz", node2);

        assert_eq!(index.get_by_class("foo"), &[node1]);
        assert_eq!(index.get_by_class("bar"), &[node1, node2]);
        assert_eq!(index.get_by_class("baz"), &[node2]);
        assert_eq!(index.get_by_class("qux"), &[]);
    }

    #[test]
    fn test_index_empty() {
        let index = DocumentIndex::default();
        assert!(index.is_empty());

        let mut index = DocumentIndex::default();
        index.register_id("test".to_string(), NodeId::new(1));
        assert!(!index.is_empty());
    }

    #[test]
    fn test_index_counts() {
        let mut index = DocumentIndex::default();
        assert_eq!(index.id_count(), 0);
        assert_eq!(index.class_count(), 0);

        index.register_id("id1".to_string(), NodeId::new(1));
        index.register_id("id2".to_string(), NodeId::new(2));
        index.register_classes("class1 class2", NodeId::new(3));

        assert_eq!(index.id_count(), 2);
        assert_eq!(index.class_count(), 2);
    }

    #[test]
    fn test_index_empty_class_string() {
        let mut index = DocumentIndex::default();
        let node = NodeId::new(1);

        index.register_classes("", node);
        assert_eq!(index.class_count(), 0);
        assert!(index.is_empty());
    }

    #[test]
    fn test_index_whitespace_only_class() {
        let mut index = DocumentIndex::default();
        let node = NodeId::new(1);

        index.register_classes("   ", node);
        index.register_classes("\t\n", node);
        assert_eq!(index.class_count(), 0);
        assert!(index.is_empty());
    }

    #[test]
    fn test_index_large_scale() {
        let mut index = DocumentIndex::default();

        for i in 0..10_000 {
            index.register_id(format!("id-{i}"), NodeId::new(i));
            index.register_classes(&format!("class-{i} shared"), NodeId::new(i));
        }

        assert_eq!(index.id_count(), 10_000);
        assert_eq!(index.class_count(), 10_001);

        assert_eq!(index.get_by_id("id-5000"), Some(NodeId::new(5000)));
        assert_eq!(index.get_by_class("class-5000"), &[NodeId::new(5000)]);
        assert_eq!(index.get_by_class("shared").len(), 10_000);
    }

    #[test]
    fn test_index_unicode_ids_and_classes() {
        let mut index = DocumentIndex::default();
        let node1 = NodeId::new(1);
        let node2 = NodeId::new(2);

        index.register_id("日本語".to_string(), node1);
        index.register_classes("emoji-😀 中文", node2);

        assert_eq!(index.get_by_id("日本語"), Some(node1));
        assert_eq!(index.get_by_class("emoji-😀"), &[node2]);
        assert_eq!(index.get_by_class("中文"), &[node2]);
    }

    #[test]
    fn test_index_special_characters() {
        let mut index = DocumentIndex::default();
        let node = NodeId::new(1);

        index.register_id("id-with-dash_and_underscore123".to_string(), node);
        index.register_classes("class:with:colons foo.bar", node);

        assert_eq!(index.get_by_id("id-with-dash_and_underscore123"), Some(node));
        assert_eq!(index.get_by_class("class:with:colons"), &[node]);
        assert_eq!(index.get_by_class("foo.bar"), &[node]);
    }
}
