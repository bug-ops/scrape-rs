//! Custom html5ever `TreeSink` that builds a `DocumentImpl` directly.
//!
//! This replaces the dependency on `markup5ever_rcdom` by providing a
//! purpose-built sink that is compatible with `html5ever 0.39`.
//!
//! The sink also holds the limits of a parse: it records the first one passed and counts the
//! elements it creates against a budget taken from the input length.

use std::{
    borrow::Cow,
    cell::{Ref, RefCell},
    collections::HashSet,
    sync::OnceLock,
};

use html5ever::{
    QualName,
    interface::{Attribute, ElementFlags, NodeOrText, QuirksMode, TreeSink},
    tendril::StrTendril,
};

use super::{ParseError, ParseResult, feed::feed, is_html_whitespace};
use crate::{
    SoupConfig,
    dom::{Attributes, Building, DocumentImpl, Namespace, NodeId, NodeKind},
};

// ── Handle ───────────────────────────────────────────────────────────────────

/// A reference to a node inside `DocBuilderSink`.
///
/// - `Document` — virtual parse-tree root (no `NodeId`)
/// - `Node` — element, text, or comment
/// - `Template` — template element and its shadow contents node
/// - `Phantom` — filtered-out node (e.g. comment with `include_comments = false`)
#[derive(Clone, Debug)]
pub enum SinkHandle {
    /// Virtual document root.
    Document,
    /// Regular element, text, or comment node.
    Node(NodeId),
    /// Template element: (`element_id`, `template_contents_id`).
    Template(NodeId, NodeId),
    /// Filtered-out node; never inserted into the tree.
    Phantom,
}

impl SinkHandle {
    pub(super) fn node_id(&self) -> Option<NodeId> {
        match self {
            Self::Document | Self::Phantom => None,
            Self::Node(id) | Self::Template(id, _) => Some(*id),
        }
    }

    fn template_contents_id(&self) -> Option<NodeId> {
        match self {
            Self::Template(_, contents) => Some(*contents),
            _ => None,
        }
    }
}

/// Place in the tree where a run of character data lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum TextSlot {
    LastChildOf(NodeId),
    Before(NodeId),
}

// ── Side tables ──────────────────────────────────────────────────────────────

/// Per-node parser state, indexed by node id: ids are dense, so nothing needs hashing.
/// An id without an entry reads as the default value.
#[derive(Debug, Default)]
struct NodeTable<T>(Vec<T>);

impl<T: Default> NodeTable<T> {
    fn with_capacity(capacity: usize) -> Self {
        Self(Vec::with_capacity(capacity))
    }

    fn get(&self, id: NodeId) -> Option<&T> {
        self.0.get(id.index())
    }

    /// Removes and returns the entry of `id`, without growing the table.
    fn take(&mut self, id: NodeId) -> T {
        self.0.get_mut(id.index()).map_or_default(std::mem::take)
    }

    /// Returns the entry of `id`, growing the table up to it.
    fn entry(&mut self, id: NodeId) -> &mut T {
        let index = id.index();
        if index >= self.0.len() {
            self.0.resize_with(index + 1, T::default);
        }
        &mut self.0[index]
    }
}

// ── Limits ───────────────────────────────────────────────────────────────────

/// Elements allowed for the `html`, `head` and `body` a document implies.
const IMPLIED_ELEMENTS: usize = 16;

/// What the parser may still create.
///
/// An element written in the source takes at least two bytes per unit of cost, so half the input
/// length pays for the source itself; [`SoupConfig::max_extra_nodes`] pays for what the tree
/// builder adds.
#[derive(Debug)]
struct ElementBudget(usize);

impl ElementBudget {
    fn new(input_len: usize, max_extra_nodes: usize) -> Self {
        Self((IMPLIED_ELEMENTS + input_len / 2).saturating_add(max_extra_nodes))
    }

    /// Takes the cost of an element with `attrs`, or returns `false` when it cannot be paid.
    fn charge(&mut self, attrs: &[Attribute]) -> bool {
        let bytes: usize = attrs.iter().map(|attr| attr.name.local.len() + attr.value.len()).sum();
        let left = self.0.checked_sub(1 + attrs.len() + bytes / 64);
        self.0 = left.unwrap_or(0);
        left.is_some()
    }
}

/// The html5ever name of a node.
#[derive(Debug, Default)]
enum ElementName {
    #[default]
    Unnamed,
    Held(QualName),
    /// Dropped because the tree builder no longer refers to the element.
    Released,
}

/// Number of held names below which none are released.
const MIN_HELD_NAMES: usize = 4096;

/// The names `elem_name` answers from, kept only while the tree builder can ask for them.
///
/// Names of closed elements are dropped during the parse, so that parse time and memory do not
/// grow with the number of distinct tag names.
#[derive(Debug)]
struct ElementNames {
    by_node: NodeTable<ElementName>,
    /// Nodes whose name is held.
    held: Vec<NodeId>,
    release_at: usize,
}

impl ElementNames {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            by_node: NodeTable::with_capacity(capacity),
            held: Vec::new(),
            release_at: MIN_HELD_NAMES,
        }
    }

    fn insert(&mut self, node: NodeId, name: QualName) {
        *self.by_node.entry(node) = ElementName::Held(name);
        self.held.push(node);
    }

    fn get(&self, node: NodeId) -> Option<&QualName> {
        match self.by_node.get(node) {
            Some(ElementName::Held(name)) => Some(name),
            other => {
                debug_assert!(
                    !matches!(other, Some(ElementName::Released)),
                    "name of {node:?} was released while the tree builder refers to it"
                );
                None
            }
        }
    }

    fn release_all_but(&mut self, live: &HashSet<NodeId>) {
        let by_node = &mut self.by_node;
        self.held.retain(|&node| {
            let keep = live.contains(&node);
            if !keep {
                *by_node.entry(node) = ElementName::Released;
            }
            keep
        });
        // Waiting for the count to double keeps the work linear in the number of elements.
        self.release_at = MIN_HELD_NAMES.max(2 * self.held.len());
    }
}

// ── Inner mutable state ───────────────────────────────────────────────────────

struct SinkInner {
    document: DocumentImpl<Building>,
    config: SoupConfig,
    /// Depth of each `NodeId`, used for max-depth enforcement.
    depth_map: NodeTable<u32>,
    /// Depth of the root element: a fragment's hidden `html` wrapper is charged as in a document.
    root_depth: usize,
    /// Whitespace held back until more text shows whether it belongs to a longer run; html5ever
    /// splits one run into chunks at line breaks and character references.
    pending_blank: Option<(TextSlot, StrTendril)>,
    /// Places where a comment was left out of the tree: blank text there is not merged into the
    /// text before it, so that text parses the same as when the comment is kept. A held run of
    /// another place stays, as it does when the comment is kept.
    skipped_comments: HashSet<TextSlot>,
    /// Held runs that a table took the place of: foster-parented text lands before the table and
    /// continues them.
    blank_before_table: NodeTable<Option<StrTendril>>,
    /// Comments seen before the root element, which adopts them.
    leading_comments: Vec<NodeId>,
    /// Source line of the token being processed, counted from 1.
    line: usize,
    /// The first limit passed; the parse stops at it.
    passed_limit: Option<ParseError>,
    /// The first error html5ever reported, kept in strict mode only. It does not stop the parse,
    /// as a limit passed later takes precedence.
    strict_error: Option<ParseError>,
    budget: ElementBudget,
    /// Set of nodes that are `MathML` annotation-xml integration points.
    mathml_annotation_integration_points: HashSet<NodeId>,
    /// Attribute names of the elements that repeated tags add to; scanning them per name would be
    /// quadratic over a document full of repeated `<body>` tags.
    merged_names: NodeTable<Option<HashSet<String>>>,
    /// Whether a `selectedcontent` element was created, which needs filling after the parse.
    has_selected_content: bool,
    /// Elements the tree builder asked for.
    #[cfg(test)]
    created: usize,
    /// Bytes of input the tokenizer was given.
    #[cfg(test)]
    fed: usize,
}

impl SinkInner {
    fn new(config: SoupConfig, capacity: usize, input_len: usize) -> Self {
        Self {
            budget: ElementBudget::new(input_len, config.max_extra_nodes),
            document: DocumentImpl::<Building>::with_capacity(capacity),
            config,
            depth_map: NodeTable::with_capacity(capacity),
            root_depth: 1,
            pending_blank: None,
            skipped_comments: HashSet::new(),
            blank_before_table: NodeTable::default(),
            leading_comments: Vec::new(),
            line: 1,
            passed_limit: None,
            strict_error: None,
            mathml_annotation_integration_points: HashSet::new(),
            merged_names: NodeTable::default(),
            has_selected_content: false,
            #[cfg(test)]
            created: 0,
            #[cfg(test)]
            fed: 0,
        }
    }

    /// Records `depth` for `node`, flagging the parse when it is over the limit.
    fn set_depth(&mut self, node: NodeId, depth: usize) {
        if depth > self.config.max_depth {
            self.exceed_depth();
        }
        self.store_depth(node, depth);
    }

    /// A depth beyond `u32` is over any reachable limit, so saturating loses nothing.
    fn store_depth(&mut self, node: NodeId, depth: usize) {
        *self.depth_map.entry(node) = u32::try_from(depth).unwrap_or(u32::MAX);
    }

    fn exceed_depth(&mut self) {
        let error =
            ParseError::MaxDepthExceeded { max_depth: self.config.max_depth, line: self.line };
        self.pass_limit(error);
    }

    fn pass_limit(&mut self, error: ParseError) {
        self.passed_limit.get_or_insert(error);
    }

    /// Returns the recorded depth of `node`, or 0 before it has one.
    fn depth(&self, node: NodeId) -> usize {
        self.depth_map.get(node).map_or(0, |&depth| depth as usize)
    }

    /// Recalculates `depth_map` for `node` and all its descendants,
    /// given that `node` is now at `new_depth`.
    fn recalc_subtree_depths(&mut self, node: NodeId, new_depth: usize) {
        self.set_depth(node, new_depth);
        let mut stack = vec![node];
        while let Some(current) = stack.pop() {
            let child_depth = self.depth(current) + 1;
            let mut child = self.document.first_child(current);
            while let Some(child_id) = child {
                self.set_depth(child_id, child_depth);
                stack.push(child_id);
                child = self.document.next_sibling(child_id);
            }
        }
    }

    /// Adds character data to `slot`, merging it into a text node already there.
    ///
    /// Only `text` is scanned, so a run of many chunks stays linear: a held run is blank already.
    fn add_text(&mut self, slot: TextSlot, text: &StrTendril) {
        let held = self
            .pending_blank
            .take_if(|(pending, _)| *pending == slot)
            .map(|(_, blank)| blank)
            .or_else(|| match slot {
                TextSlot::Before(sibling) => self.blank_before_table.take(sibling),
                TextSlot::LastChildOf(_) => None,
            });
        if !self.config.preserve_whitespace && is_html_whitespace(text) {
            if held.is_some()
                || self.skipped_comments.contains(&slot)
                || !self.merge_text(slot, text)
            {
                let mut run = held.unwrap_or_default();
                run.push_tendril(text);
                self.pending_blank = Some((slot, run));
            }
            return;
        }
        self.skipped_comments.remove(&slot);

        let content = held.map_or_else(
            || text.clone(),
            |mut run| {
                run.push_tendril(text);
                run
            },
        );
        if self.merge_text(slot, &content) {
            return;
        }
        let node_id = self.document.create_text(&*content);
        match slot {
            TextSlot::LastChildOf(parent) => {
                self.attach(&SinkHandle::Node(parent), &SinkHandle::Node(node_id));
            }
            TextSlot::Before(sibling) => self.insert_before(sibling, node_id),
        }
    }

    /// Appends `text` to the text node already at `slot`, if there is one.
    fn merge_text(&mut self, slot: TextSlot, text: &str) -> bool {
        match slot {
            TextSlot::LastChildOf(parent) => {
                self.document.try_append_text_to_last_child(parent, text)
            }
            TextSlot::Before(sibling) => self
                .document
                .get(sibling)
                .and_then(|n| n.prev_sibling)
                .is_some_and(|prev| self.document.try_append_text_to_node(prev, text)),
        }
    }

    /// Ends the run at a comment left out of the tree, as the comment node would.
    fn skip_comment(&mut self, slot: TextSlot) {
        self.end_text_run(slot);
        self.skipped_comments.insert(slot);
    }

    /// Drops held whitespace once a node takes its place, which ends the text run.
    fn end_text_run(&mut self, slot: TextSlot) {
        if self.pending_blank.as_ref().is_some_and(|(pending, _)| *pending == slot) {
            self.pending_blank = None;
        }
        if let TextSlot::Before(sibling) = slot {
            self.blank_before_table.take(sibling);
        }
    }

    /// Ends the run of `parent` at its new `child`, setting a run aside when the child is a table.
    fn end_text_run_at_child(&mut self, parent: NodeId, child: NodeId) {
        let slot = TextSlot::LastChildOf(parent);
        if self.pending_blank.as_ref().is_none_or(|(pending, _)| *pending != slot) {
            return;
        }
        let is_table =
            self.document.get(child).is_some_and(|node| node.kind.tag_name() == Some("table"));
        if let Some((_, run)) = self.pending_blank.take()
            && is_table
        {
            *self.blank_before_table.entry(child) = Some(run);
        }
    }

    /// Inserts `node` before `sibling`, applying the depth limit to the inserted subtree.
    fn insert_before(&mut self, sibling: NodeId, node: NodeId) {
        self.end_text_run(TextSlot::Before(sibling));
        self.document.insert_before(sibling, node);
        let parent_depth = self.document.parent(sibling).map_or(0, |parent| self.depth(parent));
        self.recalc_subtree_depths(node, parent_depth + 1);
    }

    /// Appends a child to `parent`, unless that would exceed the maximum depth.
    fn attach(&mut self, parent: &SinkHandle, child: &SinkHandle) {
        let Some(child_id) = child.node_id() else {
            if let SinkHandle::Node(id) | SinkHandle::Template(_, id) = parent {
                self.skip_comment(TextSlot::LastChildOf(*id));
            }
            return;
        };
        let parent_depth = match parent {
            SinkHandle::Document => 0,
            SinkHandle::Node(id) | SinkHandle::Template(_, id) => self.depth(*id),
            SinkHandle::Phantom => return,
        };

        if let SinkHandle::Node(id) | SinkHandle::Template(_, id) = parent {
            self.end_text_run_at_child(*id, child_id);
        }

        let child_depth = match parent {
            SinkHandle::Document => self.root_depth,
            _ => parent_depth + 1,
        };
        if child_depth > self.config.max_depth {
            self.exceed_depth();
            return;
        }
        self.store_depth(child_id, child_depth);
        // The adoption agency fills an element while it is detached, so its subtree moves with it.
        if self.document.first_child(child_id).is_some() {
            self.recalc_subtree_depths(child_id, child_depth);
        }
        // Template contents are detached, so they inherit the template's depth explicitly.
        if let Some(contents_id) = child.template_contents_id() {
            self.store_depth(contents_id, child_depth);
        }

        match parent {
            SinkHandle::Document => match self.document.root() {
                None => self.adopt_document_child(child_id),
                Some(root) => self.document.append_child(root, child_id),
            },
            SinkHandle::Node(parent_id) => {
                self.document.append_child(*parent_id, child_id);
            }
            SinkHandle::Template(_, contents_id) => {
                self.document.append_child(*contents_id, child_id);
            }
            SinkHandle::Phantom => {}
        }
    }

    /// Makes an element the root; anything earlier waits to become its first children.
    fn adopt_document_child(&mut self, child: NodeId) {
        if !self.document.get(child).is_some_and(|node| node.kind.is_element()) {
            self.leading_comments.push(child);
            return;
        }
        self.document.set_root(child);
        for comment in std::mem::take(&mut self.leading_comments) {
            self.document.append_child(child, comment);
        }
    }

    /// Fills the first `selectedcontent` of every single-choice `select` with a copy of the
    /// content of its selected option: the last one marked `selected`, else, in a drop-down, the
    /// first enabled one. It is emptied when no option is selected.
    ///
    /// A copy that would nest deeper than `max_depth` is not made, and the `selectedcontent`
    /// stays as written.
    ///
    /// Unlike the HTML standard, a `select multiple` is left alone, as copies of all its options
    /// would be found twice, and only the first `selectedcontent` is filled, as filling every one
    /// gives output quadratic in the input.
    ///
    /// This runs after the parse because html5ever reports an option only for an explicit
    /// `</option>`, so options closed by the next tag would be missed.
    fn fill_selected_content(&mut self) {
        if !self.has_selected_content {
            return;
        }
        for select in self.selects() {
            let Some(content) = select.content else { continue };
            let option = select.selected.or(select.first_enabled);
            if option.is_some_and(|option| {
                self.depth(content) + self.height(option) > self.config.max_depth
            }) {
                continue;
            }
            while let Some(child) = self.document.first_child(content) {
                self.document.remove_from_parent(child);
            }
            if let Some(option) = option {
                self.copy_children(option, content);
            }
        }
    }

    /// The single-choice `select` elements of the tree with what fills their `selectedcontent`.
    /// The traversal does not enter an option or a `selectedcontent`.
    fn selects(&self) -> Vec<Select> {
        let mut selects: Vec<Select> = Vec::new();
        let mut stack: Vec<(NodeId, Option<usize>)> =
            self.document.root().map(|root| (root, None)).into_iter().collect();
        while let Some((id, mut owner)) = stack.pop() {
            match self.html_name(id) {
                Some("select") => {
                    owner = (!self.has_attribute(id, "multiple")).then(|| {
                        selects
                            .push(Select { drop_down: self.is_drop_down(id), ..Select::default() });
                        selects.len() - 1
                    });
                }
                Some("option") => {
                    if let Some(select) = owner.and_then(|index| selects.get_mut(index)) {
                        if self.has_attribute(id, "selected") {
                            select.selected = Some(id);
                        } else if select.drop_down
                            && select.first_enabled.is_none()
                            && !self.is_disabled_option(id)
                        {
                            select.first_enabled = Some(id);
                        }
                    }
                    continue;
                }
                Some("selectedcontent") => {
                    if let Some(select) = owner.and_then(|index| selects.get_mut(index)) {
                        select.content.get_or_insert(id);
                    }
                    continue;
                }
                _ => {}
            }
            // Pushed last to first, so that they are visited in document order.
            let mut child = self.document.last_child(id);
            while let Some(child_id) = child {
                stack.push((child_id, owner));
                child = self.document.prev_sibling(child_id);
            }
        }
        selects
    }

    fn html_name(&self, id: NodeId) -> Option<&str> {
        match &self.document.get(id)?.kind {
            NodeKind::Element { name, namespace: Namespace::Html, .. } => Some(name),
            _ => None,
        }
    }

    fn has_attribute(&self, id: NodeId, attribute: &str) -> bool {
        self.document.get(id).is_some_and(|node| node.kind.attribute(attribute).is_some())
    }

    /// Whether the `select` shows one row, so that it selects an option on its own.
    fn is_drop_down(&self, select: NodeId) -> bool {
        let size = self.document.get(select).and_then(|node| node.kind.attribute("size"));
        // HTML reads the number at the start of the value; no number and 0 both mean 1.
        let size = size.unwrap_or_default().trim_ascii_start().trim_prefix('+');
        let digits = size.split(|c: char| !c.is_ascii_digit()).next().unwrap_or_default();
        matches!(digits.trim_start_matches('0'), "" | "1")
    }

    fn is_disabled_option(&self, option: NodeId) -> bool {
        self.has_attribute(option, "disabled")
            || self.document.parent(option).is_some_and(|parent| {
                self.html_name(parent) == Some("optgroup") && self.has_attribute(parent, "disabled")
            })
    }

    /// The number of levels below `node`, template contents included, which share the depth of
    /// their template.
    fn height(&self, node: NodeId) -> usize {
        let mut height = 0;
        let mut pending = vec![(node, 0)];
        while let Some((id, level)) = pending.pop() {
            height = height.max(level);
            pending.extend(self.document.children(id).map(|child| (child, level + 1)));
            pending.extend(self.document.template_contents(id).map(|contents| (contents, level)));
        }
        height
    }

    /// Appends a deep copy of the children of `source` to `target`.
    fn copy_children(&mut self, source: NodeId, target: NodeId) {
        let mut pending = vec![(source, target)];
        while let Some((source, target)) = pending.pop() {
            let depth = self.depth(target) + 1;
            let mut child = self.document.first_child(source);
            while let Some(child_id) = child {
                child = self.document.next_sibling(child_id);
                let Some(kind) = self.document.get(child_id).map(|node| node.kind.clone()) else {
                    continue;
                };
                let copy = match kind {
                    NodeKind::Element { name, namespace, attributes, .. } => {
                        if is_left_out_of_copy(namespace, &name) {
                            continue;
                        }
                        self.document.create_element_in(namespace, name, attributes)
                    }
                    NodeKind::Text { content } => self.document.create_text(content),
                    NodeKind::Comment { content } => self.document.create_comment(content),
                };
                self.set_depth(copy, depth);
                self.document.append_child(target, copy);
                pending.push((child_id, copy));
                if let Some(contents) = self.document.template_contents(child_id) {
                    let copied =
                        self.document.create_element("template-contents", Attributes::default());
                    self.document.set_template_contents(copy, copied);
                    self.set_depth(copied, depth);
                    pending.push((contents, copied));
                }
            }
        }
    }

    /// Applies the error policy: a passed limit always fails, html5ever diagnostics only fail in
    /// strict mode.
    fn check(&mut self) -> ParseResult<()> {
        self.passed_limit.take().or_else(|| self.strict_error.take()).map_or(Ok(()), Err)
    }

    /// Adds the attributes of a repeated `<html>` or `<body>` tag that the element lacks.
    fn add_missing_attributes(&mut self, node_id: NodeId, attrs: &[Attribute]) {
        let Some(node) = self.document.get_mut(node_id) else { return };
        let NodeKind::Element { attributes, .. } = &mut node.kind else { return };
        let names = self
            .merged_names
            .entry(node_id)
            .get_or_insert_with(|| attributes.iter().map(|(name, _)| name.to_owned()).collect());

        for attr in attrs {
            let key = attribute_key(&attr.name);
            if names.insert(key.clone()) {
                attributes.push_absent(key, attr.value.to_string());
            }
        }
    }

    /// Returns `attrs` if the limits leave room for an element with them, else none.
    fn admit_attributes<'a>(&mut self, attrs: &'a [Attribute]) -> &'a [Attribute] {
        let line = self.line;
        // Long tags are refused while they are read; this covers the limit for every element.
        if attrs.len() > self.config.max_attributes {
            let max_attributes = self.config.max_attributes;
            self.pass_limit(ParseError::TooManyAttributes { max_attributes, line });
            return &[];
        }
        if !self.budget.charge(attrs) {
            let max_extra_nodes = self.config.max_extra_nodes;
            self.pass_limit(ParseError::TooManyNodes { max_extra_nodes, line });
            return &[];
        }
        attrs
    }

    /// Creates an element node from html5ever attributes and stores its `QualName` for `elem_name`
    /// lookups.
    fn make_element(
        &mut self,
        name: &QualName,
        attrs: &[Attribute],
        flags: &ElementFlags,
        names: &RefCell<ElementNames>,
    ) -> SinkHandle {
        let attrs = self.admit_attributes(attrs);
        let tag_name = name.local.to_string();
        self.has_selected_content |= tag_name == "selectedcontent";
        // The tokenizer drops repeated names, so every key is new.
        let mut attributes = Attributes::with_capacity(attrs.len());
        for attr in attrs {
            attributes.push_absent(attribute_key(&attr.name), attr.value.to_string());
        }

        let node_id = self.document.create_element_in(namespace_of(name), tag_name, attributes);
        names.borrow_mut().insert(node_id, name.clone());
        #[cfg(test)]
        {
            self.created += 1;
        }

        if flags.mathml_annotation_xml_integration_point {
            self.mathml_annotation_integration_points.insert(node_id);
        }

        if flags.template {
            let contents_id =
                self.document.create_element("template-contents", Attributes::default());
            self.document.set_template_contents(node_id, contents_id);
            SinkHandle::Template(node_id, contents_id)
        } else {
            SinkHandle::Node(node_id)
        }
    }
}

/// The name an attribute is stored, matched and serialized under.
fn attribute_key(name: &QualName) -> String {
    match &name.prefix {
        Some(prefix) if !prefix.is_empty() => format!("{prefix}:{}", name.local),
        _ => name.local.to_string(),
    }
}

fn namespace_of(name: &QualName) -> Namespace {
    if name.ns == html5ever::ns!(svg) {
        Namespace::Svg
    } else if name.ns == html5ever::ns!(mathml) {
        Namespace::MathMl
    } else {
        Namespace::Html
    }
}

/// Elements that are not copied into `selectedcontent`, with all they contain.
fn is_left_out_of_copy(namespace: Namespace, name: &str) -> bool {
    match namespace {
        Namespace::Html => matches!(name, "script" | "frame" | "iframe" | "embed" | "object"),
        Namespace::Svg => name == "script",
        Namespace::MathMl | Namespace::Xml => false,
    }
}

/// What a single-choice `select` shows in its `selectedcontent`.
#[derive(Debug, Default)]
struct Select {
    drop_down: bool,
    content: Option<NodeId>,
    selected: Option<NodeId>,
    first_enabled: Option<NodeId>,
}

// ── Public sink ───────────────────────────────────────────────────────────────

/// A `TreeSink` that builds a `DocumentImpl<Building>` directly.
///
/// Uses `RefCell` for interior mutability because `TreeSink` methods take `&self`.
/// `names` is a separate `RefCell` so `elem_name` can borrow it while other
/// `TreeSink` calls hold a borrow on `inner`.
pub struct DocBuilderSink {
    inner: RefCell<SinkInner>,
    /// Maps `NodeId` to the original `QualName` from html5ever.
    ///
    /// Kept separate from `inner` so `elem_name` can borrow it independently.
    names: RefCell<ElementNames>,
}

impl DocBuilderSink {
    /// Creates a new sink with the given parse configuration and arena capacity, for an input of
    /// `input_len` bytes.
    pub(crate) fn new(config: SoupConfig, capacity: usize, input_len: usize) -> Self {
        Self {
            inner: RefCell::new(SinkInner::new(config, capacity, input_len)),
            names: RefCell::new(ElementNames::with_capacity(capacity)),
        }
    }

    pub(super) fn max_attributes(&self) -> usize {
        self.inner.borrow().config.max_attributes
    }

    /// Fails the parse for a tag that has too many attributes on `line`.
    pub(super) fn exceed_attributes(&self, line: usize) {
        let inner = &mut *self.inner.borrow_mut();
        let max_attributes = inner.config.max_attributes;
        inner.pass_limit(ParseError::TooManyAttributes { max_attributes, line });
    }

    pub(super) fn has_passed_limit(&self) -> bool {
        self.inner.borrow().passed_limit.is_some()
    }

    pub(super) fn wants_release(&self) -> bool {
        let names = self.names.borrow();
        names.held.len() >= names.release_at
    }

    /// Drops the names of all nodes outside `live`, the ones the tree builder refers to.
    pub(super) fn release_names(&self, live: &HashSet<NodeId>) {
        self.names.borrow_mut().release_all_but(live);
    }

    #[cfg(test)]
    pub(super) fn count_fed(&self, bytes: usize) {
        self.inner.borrow_mut().fed += bytes;
    }

    /// Elements created, names held and bytes fed so far.
    #[cfg(test)]
    pub(super) fn counts(&self) -> (usize, usize, usize) {
        let inner = self.inner.borrow();
        (inner.created, self.names.borrow().held.len(), inner.fed)
    }

    /// Consumes the sink and returns the finished document.
    ///
    /// # Errors
    ///
    /// Returns `MaxDepthExceeded`, `TooManyAttributes` or `TooManyNodes` if the HTML passed a
    /// limit of `config`, or `MalformedHtml` if it is malformed and `config.strict_mode` is set.
    pub(crate) fn finish_document(self) -> ParseResult<crate::dom::Document> {
        let mut inner = self.inner.into_inner();
        inner.fill_selected_content();
        inner.check()?;
        Ok(inner.document.build())
    }
}

// ── Placeholder QualName ──────────────────────────────────────────────────────

fn placeholder_qual_name<'a>() -> &'a QualName {
    static PLACEHOLDER: OnceLock<QualName> = OnceLock::new();
    PLACEHOLDER
        .get_or_init(|| QualName::new(None, html5ever::ns!(html), html5ever::local_name!("")))
}

// ── TreeSink impl ─────────────────────────────────────────────────────────────

impl TreeSink for DocBuilderSink {
    type Handle = SinkHandle;
    type Output = Self;
    /// `Ref<'a, QualName>` implements `ElemName` in markup5ever 0.39.
    type ElemName<'a>
        = Ref<'a, QualName>
    where
        Self: 'a;

    fn finish(self) -> Self::Output {
        self
    }

    fn parse_error(&self, msg: Cow<'static, str>) {
        let inner = &mut *self.inner.borrow_mut();
        if inner.config.strict_mode && inner.strict_error.is_none() {
            let message = msg.into_owned();
            inner.strict_error = Some(ParseError::MalformedHtml { message, line: inner.line });
        }
    }

    fn set_current_line(&self, line_number: u64) {
        self.inner.borrow_mut().line = usize::try_from(line_number).unwrap_or(usize::MAX);
    }

    fn get_document(&self) -> Self::Handle {
        SinkHandle::Document
    }

    fn elem_name<'a>(&'a self, target: &'a Self::Handle) -> Self::ElemName<'a> {
        Ref::map(self.names.borrow(), |names| {
            target.node_id().and_then(|id| names.get(id)).unwrap_or_else(placeholder_qual_name)
        })
    }

    fn create_element(
        &self,
        name: QualName,
        attrs: Vec<Attribute>,
        flags: ElementFlags,
    ) -> Self::Handle {
        self.inner.borrow_mut().make_element(&name, &attrs, &flags, &self.names)
    }

    fn create_comment(&self, text: StrTendril) -> Self::Handle {
        let mut inner = self.inner.borrow_mut();
        if !inner.config.include_comments {
            return SinkHandle::Phantom;
        }
        let node_id = inner.document.create_comment(text.to_string());
        SinkHandle::Node(node_id)
    }

    fn create_pi(&self, _target: StrTendril, _data: StrTendril) -> Self::Handle {
        // Processing instructions are not represented in our DOM.
        SinkHandle::Phantom
    }

    fn append(&self, parent: &Self::Handle, child: NodeOrText<Self::Handle>) {
        let mut inner = self.inner.borrow_mut();
        match child {
            NodeOrText::AppendText(text) => {
                if let Some(id) = parent.template_contents_id().or_else(|| parent.node_id()) {
                    inner.add_text(TextSlot::LastChildOf(id), &text);
                }
            }
            NodeOrText::AppendNode(handle) => {
                inner.attach(parent, &handle);
            }
        }
    }

    fn append_before_sibling(&self, sibling: &Self::Handle, new_node: NodeOrText<Self::Handle>) {
        let mut inner = self.inner.borrow_mut();
        let Some(sibling_id) = sibling.node_id() else { return };

        match new_node {
            NodeOrText::AppendText(text) => inner.add_text(TextSlot::Before(sibling_id), &text),
            NodeOrText::AppendNode(handle) => {
                let Some(node_id) = handle.node_id() else {
                    inner.skip_comment(TextSlot::Before(sibling_id));
                    return;
                };
                if inner.document.get(node_id).and_then(|n| n.parent).is_some() {
                    inner.document.remove_from_parent(node_id);
                }
                inner.insert_before(sibling_id, node_id);
            }
        }
    }

    fn append_based_on_parent_node(
        &self,
        element: &Self::Handle,
        prev_element: &Self::Handle,
        child: NodeOrText<Self::Handle>,
    ) {
        let has_parent = element
            .node_id()
            .and_then(|id| self.inner.borrow().document.get(id).and_then(|n| n.parent))
            .is_some();

        if has_parent {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    fn append_doctype_to_document(
        &self,
        _name: StrTendril,
        _public_id: StrTendril,
        _system_id: StrTendril,
    ) {
        // Doctypes are not represented in our DOM.
    }

    fn get_template_contents(&self, target: &Self::Handle) -> Self::Handle {
        match target {
            SinkHandle::Template(_, contents_id) => SinkHandle::Node(*contents_id),
            _ => panic!("get_template_contents called on non-template handle"),
        }
    }

    fn same_node(&self, x: &Self::Handle, y: &Self::Handle) -> bool {
        match (x, y) {
            (SinkHandle::Document, SinkHandle::Document) => true,
            (SinkHandle::Node(a), SinkHandle::Node(b))
            | (SinkHandle::Template(a, _), SinkHandle::Template(b, _)) => a == b,
            _ => false,
        }
    }

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    fn add_attrs_if_missing(&self, target: &Self::Handle, attrs: Vec<Attribute>) {
        let Some(node_id) = target.node_id() else { return };
        self.inner.borrow_mut().add_missing_attributes(node_id, &attrs);
    }

    fn remove_from_parent(&self, target: &Self::Handle) {
        if let Some(node_id) = target.node_id() {
            self.inner.borrow_mut().document.remove_from_parent(node_id);
        }
    }

    fn reparent_children(&self, node: &Self::Handle, new_parent: &Self::Handle) {
        let (Some(src), Some(dst)) = (node.node_id(), new_parent.node_id()) else { return };
        let mut inner = self.inner.borrow_mut();
        inner.document.reparent_children(src, dst);
        // Recalculate depths for all moved children.
        let dst_depth = inner.depth(dst);
        let mut child = inner.document.get(dst).and_then(|n| n.first_child);
        while let Some(child_id) = child {
            inner.recalc_subtree_depths(child_id, dst_depth + 1);
            child = inner.document.get(child_id).and_then(|n| n.next_sibling);
        }
    }

    fn is_mathml_annotation_xml_integration_point(&self, handle: &Self::Handle) -> bool {
        handle.node_id().is_some_and(|id| {
            self.inner.borrow().mathml_annotation_integration_points.contains(&id)
        })
    }
}

// ── Convenience functions ─────────────────────────────────────────────────────

/// Builds a `DocBuilderSink`, parses a full HTML document, and returns the result.
pub fn parse_html_document(
    html: &str,
    config: &SoupConfig,
    capacity: usize,
) -> ParseResult<crate::dom::Document> {
    let sink = DocBuilderSink::new(config.clone(), capacity, html.len());
    feed(sink, html, None).finish_document()
}

/// Builds a `DocBuilderSink`, parses an HTML fragment, and returns the result.
pub fn parse_html_fragment(
    html: &str,
    context: &str,
    config: &SoupConfig,
) -> ParseResult<crate::dom::Document> {
    let context_name =
        QualName::new(None, html5ever::ns!(html), html5ever::LocalName::from(context));

    let sink = DocBuilderSink::new(config.clone(), 64, html.len());
    sink.inner.borrow_mut().root_depth = if context == "html" { 1 } else { 2 };

    finish_fragment(feed(sink, html, Some(context_name)))
}

/// Finalises a fragment sink by unwrapping the html/body wrappers that
/// html5ever adds around fragment content, then building the final `Document`.
fn finish_fragment(sink: DocBuilderSink) -> ParseResult<crate::dom::Document> {
    let mut inner = sink.inner.into_inner();
    inner.fill_selected_content();
    inner.check()?;
    let SinkInner { document: mut doc, config, .. } = inner;

    // html5ever fragment parsing wraps the content in <html><body>; unwrap it.
    let Some(root) = doc.root() else { return Ok(doc.build()) };

    let body = unwrap_single_element_child(&doc, root, "html")
        .and_then(|html_id| unwrap_single_element_child(&doc, html_id, "body"))
        .or_else(|| unwrap_single_element_child(&doc, root, "html"));

    let fragment_root = body.unwrap_or(root);

    let real_children: Vec<_> = doc
        .children(fragment_root)
        .filter(|&id| {
            doc.get(id).is_some_and(|node| match &node.kind {
                NodeKind::Comment { .. } => config.include_comments,
                NodeKind::Text { content } => {
                    config.preserve_whitespace || !is_html_whitespace(content)
                }
                NodeKind::Element { .. } => true,
            })
        })
        .collect();

    let new_root = match real_children.as_slice() {
        [] => return Ok(crate::dom::Document::default()),
        [only] => *only,
        _ => fragment_root,
    };
    doc.remove_from_parent(new_root);
    doc.set_root(new_root);

    Ok(doc.build())
}

/// Returns the first child of `parent` that is an element named `tag`.
fn unwrap_single_element_child(
    doc: &DocumentImpl<Building>,
    parent: NodeId,
    tag: &str,
) -> Option<NodeId> {
    for child_id in doc.children(parent) {
        if let Some(node) = doc.get(child_id)
            && let NodeKind::Element { name, .. } = &node.kind
            && name == tag
        {
            return Some(child_id);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sink_handle_node_id() {
        let id = NodeId::new(5);
        let h = SinkHandle::Node(id);
        assert_eq!(h.node_id(), Some(id));
        assert!(h.template_contents_id().is_none());

        let h_doc = SinkHandle::Document;
        assert!(h_doc.node_id().is_none());
    }

    #[test]
    fn test_sink_handle_template() {
        let elem = NodeId::new(1);
        let contents = NodeId::new(2);
        let h = SinkHandle::Template(elem, contents);
        assert_eq!(h.node_id(), Some(elem));
        assert_eq!(h.template_contents_id(), Some(contents));
    }

    #[test]
    fn test_same_node() {
        let sink = DocBuilderSink::new(SoupConfig::default(), 16, 0);
        let a = SinkHandle::Node(NodeId::new(1));
        let b = SinkHandle::Node(NodeId::new(1));
        let c = SinkHandle::Node(NodeId::new(2));
        assert!(sink.same_node(&a, &b));
        assert!(!sink.same_node(&a, &c));
        assert!(sink.same_node(&SinkHandle::Document, &SinkHandle::Document));
        assert!(!sink.same_node(&SinkHandle::Document, &a));
    }

    /// Verifies that consecutive text runs inside an element are coalesced into
    /// a single text node.  html5ever may emit multiple `AppendText` calls for
    /// the same parent (e.g. for `<h1>Hello World</h1>`), and the sink must
    /// merge them rather than creating sibling text nodes.
    fn find_h1_node(doc: &crate::dom::Document, id: NodeId) -> Option<NodeId> {
        let node = doc.get(id)?;
        if let NodeKind::Element { name, .. } = &node.kind
            && name == "h1"
        {
            return Some(id);
        }
        doc.children(id).find_map(|child| find_h1_node(doc, child))
    }

    #[test]
    fn test_text_coalescing_in_h1() {
        let config = SoupConfig { preserve_whitespace: true, ..SoupConfig::default() };
        let doc =
            parse_html_document("<html><body><h1>Hello World</h1></body></html>", &config, 64)
                .expect("parse failed");

        let root = doc.root().expect("document has no root");
        let h1 = find_h1_node(&doc, root).expect("h1 not found");

        let children: Vec<_> = doc.children(h1).collect();
        assert_eq!(children.len(), 1, "expected single text child, got {}", children.len());
        let text_node = doc.get(children[0]).expect("child node missing");
        match &text_node.kind {
            NodeKind::Text { content } => {
                assert_eq!(content, "Hello World");
            }
            other => panic!("expected Text node, got {other:?}"),
        }
    }
}
