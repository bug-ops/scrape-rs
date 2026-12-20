---
tags:
  - sdd
  - spec
  - dom
created: 2026-12-20
status: reverse-engineered
related:
  - "[[plan]]"
  - "[[tasks]]"
  - "[[../parser/spec]]"
  - "[[../product/SRS]]"
---

# DOM Specification

Reverse-engineered from `crates/scrape-core/src/dom/*` at version 0.2.14 (unreleased changes up to #336). Describes the arena-backed document tree, node model, tag interning, lifecycle typestate, id/class index and navigation iterators.

## 1. Overview

### Problem

HTML scraping needs a compact in-memory tree that can be built incrementally by a parser, then queried and navigated without per-node heap allocation, without `Rc`/`RefCell`, and without allowing a half-built tree to be queried.

### Goal

Provide a single contiguous arena of nodes addressed by cheap `Copy` handles (`NodeId`), a linked parent/child/sibling structure with O(1) append, a lifecycle encoded in types (`Building` to `Queryable` to `Sealed`), an id/class index built exactly once at `build()`, and lazy navigation iterators.

### Out of Scope

- Parsing HTML into the DOM (see [[../parser/spec]]).
- CSS selector compilation and matching (see [[../query/spec]]).
- Serialization of nodes to HTML/text (see [[../soup-api/spec]]).
- Public mutation of a built document (not supported; the tree is immutable after `build()`).

## 2. User Stories

### US-DOM-001: Build a tree incrementally

**AS A** parser or library integrator **I WANT** to create elements, text and comments and link them **SO THAT** an HTML tree can be assembled node by node.

- **GIVEN** a `DocumentImpl<Building>` **WHEN** I call `create_element`, `create_text`, `append_child` and `set_root` **THEN** the nodes are linked and reachable through `children`/`parent`.

### US-DOM-002: Compile-time lifecycle safety

**AS A** library user **I WANT** query/index APIs to exist only on built documents and mutators only on documents under construction **SO THAT** misuse is a compile error.

- **GIVEN** a `Document` (queryable) **WHEN** I call `create_element` **THEN** compilation fails (E0599).

### US-DOM-003: Navigate the tree lazily

**AS A** scraper author **I WANT** iterators over children, ancestors, descendants and siblings **SO THAT** I can walk the tree without collecting vectors.

- **GIVEN** a built document **WHEN** I call `descendants(root)` **THEN** nodes are yielded depth-first in pre-order, excluding `root`.

### US-DOM-004: Fast id/class lookup

**AS A** query engine **I WANT** an index from id and class token to nodes **SO THAT** simple `#id` and `.class` selectors avoid a full tree walk.

- **GIVEN** a built document with duplicate ids **WHEN** I look up the id **THEN** the first element in document order is returned.

### US-DOM-005: Cheap tag comparison

**AS A** query engine **I WANT** common HTML tags interned as a one-byte `TagId` **SO THAT** tag tests are integer comparisons.

- **GIVEN** the name `"div"` **WHEN** `TagId::from_name` is called **THEN** `TagId::Div` is returned and `as_str()` yields `"div"`.

## 3. Functional Requirements

### FR-DOM-001: Arena allocation order
WHEN an item is allocated in the arena THE SYSTEM SHALL store it in a contiguous `Vec` and return its allocation-order index (0, 1, 2, ...) in O(1) amortized time.
**Priority**: must
**Source**: `crates/scrape-core/src/dom/arena.rs` (`Arena::alloc`, `with_capacity`)
**Verified by**: `dom/arena.rs` tests `alloc_returns_sequential_indices`, `with_capacity_preallocates`, `len_and_is_empty`, `iter_enumerates_all_items`

### FR-DOM-002: Checked arena access
WHEN an index outside the arena is requested via `get`/`get_mut` THE SYSTEM SHALL return `None`; the `Index`/`IndexMut` operators SHALL panic for out-of-range indices.
**Priority**: must
**Source**: `dom/arena.rs` (`get`, `get_mut`, `impl Index/IndexMut`)
**Verified by**: `dom/arena.rs` tests `get_returns_none_for_invalid_index`, `index_operator_accesses_items`, `index_mut_allows_modification` (the panic path is not tested)

### FR-DOM-003: Opaque node handle
THE SYSTEM SHALL identify nodes by `NodeId`, a `Copy + Eq + Hash` wrapper over `usize` whose constructor and raw value are `pub(crate)`, so external code cannot forge ids.
**Priority**: must
**Source**: `dom/node.rs` (`NodeId`)
**Verified by**: `dom/node.rs` test `node_id_equality`; out-of-range ids tolerated by `Tag::new` in `tests/acceptance_275.rs` `test_tag_new_out_of_range_id_yields_nothing`

### FR-DOM-004: Node kinds
THE SYSTEM SHALL represent every node as one of `NodeKind::Element { tag_id, name, attributes: HashMap<String,String> }`, `NodeKind::Text { content }` or `NodeKind::Comment { content }`.
**Priority**: must
**Source**: `dom/node.rs` (`NodeKind`)
**Verified by**: `dom/node.rs` tests `node_kind_element`, `node_kind_text`, `node_kind_comment`

### FR-DOM-005: Node kind accessors
WHEN an accessor (`tag_id`, `tag_name`, `attributes`, `is_tag`, `as_text`, `as_comment`, `is_element`, `is_text`, `is_comment`) is called on a kind that does not match THE SYSTEM SHALL return `None`/`false`.
**Priority**: must
**Source**: `dom/node.rs` (`impl NodeKind`)
**Verified by**: `dom/node.rs` tests `node_kind_element/text/comment` (`is_tag` has no direct unit test)

### FR-DOM-006: Linked node structure with read-only kind
THE SYSTEM SHALL store per-node `parent`, `first_child`, `last_child`, `prev_sibling`, `next_sibling` links as `pub(crate)` fields and expose only `Node::kind()` publicly, so tree links are mutated solely through the owning document.
**Priority**: must
**Source**: `dom/node.rs` (`Node`, `Node::kind`)
**Verified by**: `dom/node.rs` tests `node_element_constructor`, `node_text_constructor`, `node_comment_constructor`; doctest on `Node::kind`

### FR-DOM-007: Element node derives its tag id
WHEN an element node is created from a name THE SYSTEM SHALL compute `tag_id = TagId::from_name(&name)` and keep the name string as given.
**Priority**: must
**Source**: `dom/node.rs` (`Node::element`)
**Verified by**: `dom/node.rs` test `node_element_constructor`; `dom/document.rs` test `document_create_element`

### FR-DOM-008: Tag interning
WHEN `TagId::from_name` receives one of the 112 known lowercase HTML tag names THE SYSTEM SHALL return the matching variant; for any other string (including different case such as `DIV`, custom elements, `svg`) it SHALL return `TagId::Unknown`.
**Priority**: must
**Source**: `dom/tag_id.rs` (`TagId::from_name`)
**Verified by**: `dom/tag_id.rs` tests `test_tag_id_interning`, `test_tag_id_case_sensitivity`, `test_tag_id_all_standard_tags`, `test_tag_id_unknown_roundtrip`

### FR-DOM-009: Tag canonical name
WHEN `TagId::as_str` is called THE SYSTEM SHALL return `Some(canonical_lowercase_name)` for known tags and `None` for `Unknown`, as a `const fn`, such that `from_name(as_str(t)) == t` for known tags.
**Priority**: must
**Source**: `dom/tag_id.rs` (`TagId::as_str`)
**Verified by**: `dom/tag_id.rs` tests `test_tag_id_as_str`, `test_tag_id_roundtrip` (only 9 and 14 tags sampled; no exhaustive round-trip over all 112)

### FR-DOM-010: Tag id is one byte
THE SYSTEM SHALL declare `TagId` as `#[repr(u8)]` with `Unknown = 0` and stable discriminants 1..=112.
**Priority**: should
**Source**: `dom/tag_id.rs` (`enum TagId`)
**Verified by**: `dom/tag_id.rs` test `test_tag_id_memory_size`

### FR-DOM-011: Sealed lifecycle states
THE SYSTEM SHALL define the zero-sized, `Copy + Default` states `Building`, `Queryable`, `Sealed` implementing a sealed `DocumentState` trait, plus marker traits `MutableState` (implemented only by `Building`) and `QueryableState` (implemented by `Queryable` and `Sealed`); external crates cannot add states.
**Priority**: must
**Source**: `dom/state.rs`
**Verified by**: `dom/state.rs` tests `states_are_copy`, `states_are_default`, `states_are_zero_sized`, `building_is_mutable_state`, `queryable_is_queryable_state`

### FR-DOM-012: One-way state transitions
WHEN `DocumentImpl<Building>::build()` is called THE SYSTEM SHALL consume the document and return `DocumentImpl<Queryable>`; WHEN `DocumentImpl<Queryable>::seal()` is called it SHALL consume it and return `DocumentImpl<Sealed>`; no transition back or out of `Sealed` exists.
**Priority**: must
**Source**: `dom/document.rs` (`build`, `seal`)
**Verified by**: doctest on `DocumentImpl::build`; `seal()` has no test (none found)

### FR-DOM-013: Mutators only while building
THE SYSTEM SHALL expose `create_element`, `create_text`, `create_comment`, `append_child`, `insert_before`, `remove_from_parent`, `reparent_children`, `try_append_text_to_last_child`, `try_append_text_to_node` and `set_root` only on `DocumentImpl<Building>`; calling them on a `Document` SHALL be a compile error.
**Priority**: must
**Source**: `dom/document.rs` (`impl DocumentImpl<Building>`)
**Verified by**: `compile_fail,E0599` doctest on `DocumentImpl::build`

### FR-DOM-014: Public `Document` alias and default
THE SYSTEM SHALL define `Document = DocumentImpl<Queryable>`; `Document::default()` SHALL be an empty queryable document (no root, no nodes); `DocumentImpl<Building>::default()` SHALL equal `new()`.
**Priority**: must
**Source**: `dom/document.rs` (`type Document`, `impl Default`)
**Verified by**: indirectly `tests/issue_322.rs` `test_fragment_of_excluded_comment_has_no_root`, `tests/navigation.rs` `navigation_empty_document`

### FR-DOM-015: Construction capacity
WHEN a building document is created with `new()` THE SYSTEM SHALL pre-allocate capacity for 256 nodes; with `with_capacity(n)` it SHALL pre-allocate `n`.
**Priority**: should
**Source**: `dom/document.rs` (`new`, `with_capacity`)
**Verified by**: none found (capacity is not observable through the API)

### FR-DOM-016: Append child with O(1) link update
WHEN `append_child(parent, child)` is called THE SYSTEM SHALL set `child.parent`, link `child.prev_sibling` to the former `last_child`, update that node's `next_sibling`, set `parent.first_child` if it was empty and set `parent.last_child = child`.
**Priority**: must
**Source**: `dom/document.rs` (`append_child`)
**Verified by**: `dom/document.rs` tests `document_parent_child_relationship`, `document_sibling_links`, `first_and_last_child`

### FR-DOM-017: Insert before sibling
WHEN `insert_before(sibling, new_child)` is called and `sibling` has a parent THE SYSTEM SHALL link `new_child` immediately before `sibling` (updating `first_child` of the parent when `sibling` was first); WHEN `sibling` has no parent it SHALL do nothing.
**Priority**: must
**Source**: `dom/document.rs` (`insert_before`)
**Verified by**: indirectly through foster-parenting in `tests/issue_322.rs` `test_foster_parented_text_keeps_the_space_before_its_table` and `tests/parse_regressions.rs` `test_max_depth_boundary_for_foster_parented_subtree`; no direct unit test

### FR-DOM-018: Detach from parent
WHEN `remove_from_parent(target)` is called on a node with a parent THE SYSTEM SHALL bridge its previous and next siblings, fix the parent's `first_child`/`last_child`, and clear the node's `parent`, `prev_sibling`, `next_sibling`; for a parentless node it SHALL do nothing. The node keeps its own children.
**Priority**: must
**Source**: `dom/document.rs` (`remove_from_parent`)
**Verified by**: indirectly via `parser/sink.rs::finish_fragment` in `tests/issue_batch_317.rs` `test_fragment_root_has_no_parent`; no direct unit test

### FR-DOM-019: Reparent children
WHEN `reparent_children(src, dst)` is called THE SYSTEM SHALL move every child of `src` to the end of `dst`'s child list in order and leave `src` with no children.
**Priority**: must
**Source**: `dom/document.rs` (`reparent_children`)
**Verified by**: indirectly through adoption-agency parsing in `tests/parse_regressions.rs` `test_adoption_agency_cannot_bypass_default_max_depth`; no direct unit test

### FR-DOM-020: In-place text merging
WHEN `try_append_text_to_last_child(parent, text)` finds a text node as the last child, or `try_append_text_to_node(node, text)` receives a text node, THE SYSTEM SHALL append to its content and return `true`; otherwise it SHALL return `false` and change nothing.
**Priority**: must
**Source**: `dom/document.rs` (`try_append_text_to_last_child`, `try_append_text_to_node`)
**Verified by**: `parser/sink.rs` test `test_text_coalescing_in_h1`; no direct unit test

### FR-DOM-021: Root designation
WHEN `set_root(id)` is called THE SYSTEM SHALL record `id` as the root; `root()` SHALL return `None` until it is set and the root survives `build()` and `seal()`.
**Priority**: must
**Source**: `dom/document.rs` (`set_root`, `root`)
**Verified by**: `dom/document.rs` test `document_root`

### FR-DOM-022: Index is built once, at `build()`
WHEN `build()` runs THE SYSTEM SHALL walk the root and its descendants in document order and register every element's `id` attribute and each ASCII-whitespace-separated `class` token; nodes not reachable from the root (template contents, detached nodes) SHALL NOT be indexed. Without a root the index is empty.
**Priority**: must
**Source**: `dom/document.rs` (`build`, `build_index`)
**Verified by**: `tests/acceptance_269.rs` `test_parse_fragment_single_element_is_root_and_indexed`, `tests/acceptance_274.rs` `test_find_all_template_contents_are_not_matched`, `tests/parse_regressions.rs` `test_leading_comment_does_not_become_root`

### FR-DOM-023: Id lookup semantics
WHEN `DocumentIndex::get_by_id(id)` is called THE SYSTEM SHALL return the first element in document order carrying that id, or `None`; the crate-internal `get_all_by_id` SHALL return every element with that id in document order. Matching is case-sensitive and exact.
**Priority**: must
**Source**: `dom/index.rs` (`register_id`, `get_by_id`, `get_all_by_id`)
**Verified by**: `dom/index.rs` tests `test_index_register_id`, `test_index_unicode_ids_and_classes`; `tests/acceptance_274.rs` `test_find_all_duplicate_id_returns_all_in_document_order`

### FR-DOM-024: Class lookup semantics
WHEN `DocumentIndex::get_by_class(token)` is called THE SYSTEM SHALL return the slice of elements having that class token in document order; classes are split on ASCII whitespace only (a non-ASCII space is part of a token) and an element repeating a token appears once.
**Priority**: must
**Source**: `dom/index.rs` (`register_classes`, `get_by_class`)
**Verified by**: `dom/index.rs` tests `test_index_register_classes`, `test_index_empty_class_string`, `test_index_whitespace_only_class`; `tests/acceptance_274.rs` `test_find_all_repeated_class_token_returns_element_once`, `test_class_tokens_split_on_ascii_whitespace_only`, `test_class_tokens_non_ascii_whitespace_is_part_of_the_token`

### FR-DOM-025: Index statistics
THE SYSTEM SHALL report `id_count()` (distinct ids), `class_count()` (distinct class tokens) and `is_empty()` (no ids and no classes).
**Priority**: could
**Source**: `dom/index.rs`
**Verified by**: `dom/index.rs` tests `test_index_counts`, `test_index_empty`, `test_index_large_scale`

### FR-DOM-026: Index only on queryable states
THE SYSTEM SHALL expose `index()` only for `S: QueryableState` (`Queryable`, `Sealed`).
**Priority**: must
**Source**: `dom/document.rs` (`impl<S: QueryableState> DocumentImpl<S>`)
**Verified by**: type system (no test); none found

### FR-DOM-027: Template contents side table
WHEN the parser records template contents THE SYSTEM SHALL keep a detached node holding the template's children in a `HashMap<NodeId, NodeId>` that is not linked into the tree, so selectors, `descendants` and text extraction do not reach it while serialization can (`template_contents` is `pub(crate)`).
**Priority**: must
**Source**: `dom/document.rs` (`set_template_contents`, `template_contents`), `serialize.rs:95`
**Verified by**: `tests/issue_327_331.rs` `test_template_contents_are_serialized`, `test_template_contents_stay_out_of_selectors_and_text`, `test_nested_template_contents_are_kept`

### FR-DOM-028: Direct navigation is total
WHEN `parent`, `first_child`, `last_child`, `next_sibling` or `prev_sibling` is called with any `NodeId` (including out of range) THE SYSTEM SHALL return `None` rather than panic when there is no such link.
**Priority**: must
**Source**: `dom/document.rs` (navigation block, built on `Arena::get`)
**Verified by**: `dom/document.rs` tests `parent_navigation`, `sibling_navigation`, `first_and_last_child`, `children_empty_for_leaf_nodes`; `tests/acceptance_275.rs`

### FR-DOM-029: Lazy structural iterators
THE SYSTEM SHALL provide `children` (first to last), `ancestors` (parent up to root, excluding the node), `descendants` (depth-first pre-order, excluding the start node), `next_siblings`, `prev_siblings` (nearest first) and `siblings` (document order, excluding the node itself) as lazy iterators over `NodeId`.
**Priority**: must
**Source**: `dom/document.rs` (`children`, `ancestors`, `descendants`, `next_siblings`, `prev_siblings`, `siblings` and the `*Iter` structs)
**Verified by**: `dom/document.rs` tests `children_iteration`, `ancestors_iteration`, `descendants_iteration`, `descendants_order_depth_first`, `next_siblings_iteration`, `prev_siblings_iteration`, `siblings_iteration`, `siblings_excludes_self`, `siblings_empty_for_only_child`, `ancestors_empty_for_root`; `tests/navigation.rs`

### FR-DOM-030: Element-only adapters
WHEN `.elements()` is called on any of the six iterators THE SYSTEM SHALL return an iterator that skips text and comment nodes (`ElementChildrenIter`, `ElementDescendantsIter`, `ElementAncestorsIter`, `ElementNextSiblingsIter`, `ElementPrevSiblingsIter`, `ElementSiblingsIter`).
**Priority**: must
**Source**: `dom/document.rs` (`element_iter!` macro)
**Verified by**: `dom/document.rs` tests `test_children_elements`, `test_descendants_elements`, `test_ancestors_elements`, `test_next_siblings_elements`, `test_prev_siblings_elements`, `test_siblings_elements`

### FR-DOM-031: Node enumeration
THE SYSTEM SHALL provide `get(id) -> Option<&Node>`, `len()`, `is_empty()` and `nodes()` (all arena nodes in allocation order, as `(NodeId, &Node)`) for every state, counting all allocated nodes including detached ones.
**Priority**: should
**Source**: `dom/document.rs` (`impl<S: DocumentState> DocumentImpl<S>`)
**Verified by**: `dom/document.rs` test `document_create_element`; `parser/tests.rs` uses `nodes()`

### FR-DOM-032: Sealed node-type markers
THE SYSTEM SHALL provide sealed marker types `ElementMarker`, `TextMarker`, `CommentMarker` implementing `NodeType::type_name()` returning `"element"`, `"text"`, `"comment"`.
**Priority**: could
**Source**: `dom/node_type.rs`
**Verified by**: `dom/node_type.rs` tests `type_names`, `markers_are_zero_sized`, `markers_are_copy`

### FR-DOM-033: Public export surface
THE SYSTEM SHALL re-export from the crate root `Document`, `DocumentImpl`, `DocumentIndex`, the three states and state traits, `Node`, `NodeId`, `NodeKind`, `NodeType` and markers, `TagId` and all iterator types, while the `dom` module itself, `Arena` and `Node` fields stay private.
**Priority**: must
**Source**: `crates/scrape-core/src/lib.rs` (`pub use dom::{...}`), `dom/mod.rs`
**Verified by**: doctests importing `scrape_core::{Building, DocumentImpl}`

## 4. Non-Functional Requirements

### NFR-PERF-DOM-001: Contiguous storage
All nodes SHALL be stored in one `Vec<Node>`; append, link and navigation operations SHALL be O(1); `descendants` SHALL use an explicit stack (no recursion). Source: `dom/arena.rs`, `dom/document.rs`.

### NFR-PERF-DOM-002: Pre-sized allocation
The parser SHALL be able to pre-size the arena (`with_capacity`) from an estimated node count to avoid reallocation. Source: `dom/document.rs`, `soup.rs` (`estimate_node_count`).

### NFR-PERF-DOM-003: One-byte tag comparison
Tag identity checks on known tags SHALL be a single `u8` comparison (`NodeKind::is_tag`). Source: `dom/tag_id.rs`, `dom/node.rs`.

### NFR-REL-DOM-001: No unsafe, no recursion on depth
The module SHALL contain no `unsafe` (workspace `unsafe_code = deny`) and traversal SHALL NOT recurse, so very deep trees cannot overflow the stack. Source: `dom/document.rs` (`DescendantsIter`, `build_index`).

### NFR-REL-DOM-002: Total navigation
Navigation methods SHALL never panic for invalid ids. Source: `dom/document.rs`.

### NFR-MNT-DOM-001: Sealed extension points
`DocumentState` and `NodeType` SHALL be sealed so new states/kinds can be added without a breaking change. Source: `dom/state.rs`, `dom/node_type.rs`.

### NFR-COM-DOM-001: Zero-cost state markers
State and node-type markers SHALL be zero-sized. Verified by `states_are_zero_sized`, `markers_are_zero_sized`.

### NFR-MNT-DOM-002: Documented public API
Public items SHALL carry doc comments (`missing_docs = warn`); `TagId` variants are exempted by `#[expect(missing_docs, reason = ...)]`. Source: `dom/tag_id.rs:9`.

## 5. Data Model

```mermaid
classDiagram
    class DocumentImpl~S~ {
        -Arena~Node~ arena
        -Option~NodeId~ root
        -DocumentIndex index
        -HashMap~NodeId,NodeId~ template_contents
        -PhantomData~S~ _state
    }
    class Node {
        -NodeKind kind
        -Option~NodeId~ parent
        -Option~NodeId~ first_child
        -Option~NodeId~ last_child
        -Option~NodeId~ prev_sibling
        -Option~NodeId~ next_sibling
    }
    class NodeKind {
        <<enum>>
        Element(tag_id, name, attributes)
        Text(content)
        Comment(content)
    }
    class DocumentIndex {
        -HashMap~String,Vec~NodeId~~ by_id
        -HashMap~String,Vec~NodeId~~ by_class
    }
    DocumentImpl "1" --> "*" Node
    Node --> NodeKind
    DocumentImpl --> DocumentIndex
```

| Entity | Fields | Notes |
|---|---|---|
| `NodeId(usize)` | arena index | `Copy`, `Eq`, `Hash`; opaque outside the crate |
| `Node` | `kind` + 5 optional links | links are crate-private |
| `NodeKind::Element` | `tag_id: TagId`, `name: String`, `attributes: HashMap<String,String>` | attribute iteration order is unspecified |
| `TagId` | 113 variants (`Unknown` + 112) | `repr(u8)` |
| `DocumentIndex` | `by_id`, `by_class` | vectors in document order |
| States | `Building`, `Queryable`, `Sealed` | ZST |

## 6. Edge Cases and Error Handling

| Case | Behaviour | Source |
|---|---|---|
| `append_child` with invalid ids | `debug_assert!` panics in debug builds; in release the child/parent links are set only where the node exists (silent partial update) | `document.rs` `append_child` |
| `insert_before` on a parentless sibling | silent no-op | `insert_before` |
| `remove_from_parent` on a parentless node | silent no-op | `remove_from_parent` |
| `get(id)` out of range | `None` | `Arena::get` |
| `Arena[]` out of range | panic (arena type is crate-private) | `arena.rs` |
| Empty/whitespace `class` | nothing registered | `register_classes` |
| Duplicate ids | all kept in order; `get_by_id` returns first | `register_id` |
| Same token twice on one element | listed once (consecutive-equal check) | `register_classes` |
| Unknown or upper-case tag name | `TagId::Unknown` | `from_name` |
| Document without root | empty index; `root()` is `None` | `build_index` |
| Node unreachable from root | not indexed, not iterated by `descendants(root)`, still counted by `len()`/`nodes()` | `build_index`, `nodes` |

## 7. Success Criteria

- SC-DOM-001: All unit tests in `dom/*.rs` and doctests of `DocumentImpl`/`Node` pass.
- SC-DOM-002: The `compile_fail,E0599` doctest on `build()` keeps failing to compile (lifecycle enforcement).
- SC-DOM-003: `descendants` of a 100-level nested document visits every node exactly once (`tests/phase19_edge_cases.rs` `test_very_deep_nesting`).
- SC-DOM-004: Indexed id/class lookups agree with full selector matching (`tests/acceptance_274.rs` `assert_fast_matches_full`).

## 8. Agent Boundaries

**Always**
- Keep `Node` link fields and `NodeId::new` crate-private.
- Keep new states/markers sealed; keep `build()` the only place that builds the index.
- Add unit tests next to the arena/document code for any new link-manipulating operation.

**Ask first**
- Making any `Building` mutator or `Node` field public or removing `DocumentImpl` from the public surface.
- Adding a `TagId` variant (discriminants are `repr(u8)`; consider the query fast paths).
- Changing the order guarantees of `DocumentIndex` lookups.

**Never**
- Add `unsafe`, `Rc`/`RefCell` or per-node `Vec` allocations to the tree.
- Allow mutation of a `Queryable`/`Sealed` document.
- Index nodes that are not reachable from the root.

## 9. Open Questions

> [!question] Silent failure on invalid ids in release builds
> `append_child` validates ids with `debug_assert!` only (`dom/document.rs` ~line 125). In release, an invalid `parent_id` still writes `child.parent = Some(parent_id)`, leaving a dangling link. All current callers are the parser, so the severity is low, but the method is `pub`.

> [!question] Building mutators remain public
> CHANGELOG [Unreleased] (#321) states "document mutators after build ... are no longer public"; `Building`-state mutators (`create_*`, `append_child`, `insert_before`, `remove_from_parent`, `reparent_children`, `set_root`) are still `pub` and re-exported through `DocumentImpl`/`Building`. Intentional (doctests rely on them) or leftover?

> [!question] No cycle or double-parent protection
> `append_child`/`insert_before` do not detect attaching an already-attached node or creating a cycle; a cycle would make `descendants`/`ancestors` loop forever. `insert_before` documents the precondition only in prose.

> [!question] Deprecated alias retained
> `NodeKind::as_element_name` is `#[deprecated(since = "0.2.0")]` (`dom/node.rs`), contradicting the pre-1.0 "remove obsolete constructs" rule; it also has no test.

> [!question] Synthetic template-contents nodes leak through `nodes()`/`len()`
> Template contents are stored as an element named `template-contents` that is allocated in the arena, so `Document::len()` and `nodes()` include these hidden elements (`parser/sink.rs` `make_element`). Consumers iterating `nodes()` can observe a tag that never appears in the source.

> [!question] `TagId` coverage is partial
> Documentation calls it "common HTML5 elements"; `svg`, `math`, `frame`, `font`, `center`, `tt`, `big`, `nobr`, etc. map to `Unknown`, and all custom elements share `Unknown`, so `NodeKind::is_tag(TagId::Unknown)` is true for every unknown tag. Not documented in `is_tag`.

> [!question] Doc/code mismatch in `Document` alias comment
> `dom/document.rs` says the alias exists "for backward compatibility", yet the project is pre-1.0 and policy says no compatibility shims.

> [!question] Missing direct tests
> No unit test exists for `insert_before`, `remove_from_parent`, `reparent_children`, `seal()`, `Document::default()`, `NodeKind::is_tag`, the `Arena` panic path, or exhaustive `TagId` round-trip.

## 10. See Also

- [[plan]]
- [[tasks]]
- [[../parser/spec]] (sole producer of documents)
- [[../query/spec]] (consumer of `DocumentIndex`, `TagId`)
- [[../soup-api/spec]] (consumer of `template_contents`)
- [[../product/SRS]]
