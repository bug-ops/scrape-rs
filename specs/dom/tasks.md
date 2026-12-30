---
tags:
  - sdd
  - tasks
  - dom
created: 2026-12-20
status: reverse-engineered
related:
  - "[[spec]]"
  - "[[plan]]"
  - "[[../parser/tasks]]"
  - "[[../product/SRS]]"
---

# DOM Tasks

## Progress

Tasks T-DOM-001..017 describe implemented behaviour (checked); T-DOM-018..024 are gaps and follow-ups (unchecked).

```mermaid
flowchart LR
    T001 --> T002 --> T003
    T003 --> T004 --> T005
    T003 --> T006
    T005 --> T007
    T006 --> T008 --> T009
    T008 --> T010
    T004 --> T011
    T003 --> T012
    T012 --> T013
    T013 --> T014
    T008 --> T015
    T001 --> T016
    T012 --> T017
    T008 --> T018
    T008 --> T019
    T008 --> T020
    T008 --> T021
    T008 --> T022
    T011 --> T023
    T011 --> T024
```

### T-DOM-001: Arena
**Context**: Contiguous `Vec` allocator.
**Spec reference**: [[spec#FR-DOM-001]], [[spec#FR-DOM-002]]
**Acceptance criteria**:
- [x] sequential indices, checked `get`, capacity pre-allocation (arena tests)
**Dependencies**: none
**Files**: `crates/scrape-core/src/dom/arena.rs`
**Complexity**: low

### T-DOM-002: NodeId and Node
**Context**: Opaque handle and linked node struct.
**Spec reference**: [[spec#FR-DOM-003]], [[spec#FR-DOM-006]], [[spec#FR-DOM-007]]
**Acceptance criteria**:
- [x] `NodeId` constructor crate-private; `Node::kind()` the only public accessor
- [x] element nodes compute `tag_id` from name
**Dependencies**: T-DOM-001
**Files**: `crates/scrape-core/src/dom/node.rs`
**Complexity**: low

### T-DOM-003: NodeKind
**Context**: Element/Text/Comment enum and accessors.
**Spec reference**: [[spec#FR-DOM-004]], [[spec#FR-DOM-005]]
**Acceptance criteria**:
- [x] all accessors return `None`/`false` for non-matching kinds (partially tested; `is_tag` read-verified)
**Dependencies**: T-DOM-002
**Files**: `crates/scrape-core/src/dom/node.rs`
**Complexity**: low

### T-DOM-004: TagId interning
**Context**: 112 known tags plus `Unknown`.
**Spec reference**: [[spec#FR-DOM-008]], [[spec#FR-DOM-009]], [[spec#FR-DOM-010]]
**Acceptance criteria**:
- [x] case-sensitive lookup, `Unknown` fallback, one-byte size
- [x] canonical-name round trip sampled in tests
**Dependencies**: T-DOM-003
**Files**: `crates/scrape-core/src/dom/tag_id.rs`
**Complexity**: low

### T-DOM-005: Typestate markers
**Context**: `Building`/`Queryable`/`Sealed` sealed states.
**Spec reference**: [[spec#FR-DOM-011]]
**Acceptance criteria**:
- [x] ZST, `Copy`, `Default`; `MutableState` only for `Building`; `QueryableState` for `Queryable` and `Sealed`
**Dependencies**: T-DOM-004
**Files**: `crates/scrape-core/src/dom/state.rs`
**Complexity**: low

### T-DOM-006: Document construction
**Context**: `new`, `with_capacity`, `Default`, `Document` alias.
**Spec reference**: [[spec#FR-DOM-014]], [[spec#FR-DOM-015]], [[spec#FR-DOM-021]]
**Acceptance criteria**:
- [x] `Document::default()` is an empty queryable document (confirmed via `navigation_empty_document`)
- [x] `root()` is `None` until `set_root`
**Dependencies**: T-DOM-005
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: low

### T-DOM-007: Node creation
**Context**: `create_element/text/comment` return fresh ids.
**Spec reference**: [[spec#FR-DOM-013]]
**Acceptance criteria**:
- [x] `document_create_element`, `document_create_text` tests
**Dependencies**: T-DOM-006
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: low

### T-DOM-008: Tree linking
**Context**: `append_child`, `insert_before`, `remove_from_parent`, `reparent_children`, text merge.
**Spec reference**: [[spec#FR-DOM-016]], [[spec#FR-DOM-017]], [[spec#FR-DOM-018]], [[spec#FR-DOM-019]], [[spec#FR-DOM-020]]
**Acceptance criteria**:
- [x] append updates parent/sibling/first/last links (unit tests)
- [x] insert/remove/reparent confirmed by parser integration tests and code reading (no direct unit tests, see T-DOM-018..020)
**Dependencies**: T-DOM-007
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: medium

### T-DOM-009: Build and index
**Context**: `build()` consumes Building and builds the id/class index in document order.
**Spec reference**: [[spec#FR-DOM-012]], [[spec#FR-DOM-022]], [[spec#FR-DOM-026]]
**Acceptance criteria**:
- [x] detached and template nodes not indexed (`test_find_all_template_contents_are_not_matched`)
- [x] fragment single-element root indexed (`test_parse_fragment_single_element_is_root_and_indexed`)
**Dependencies**: T-DOM-008
**Files**: `crates/scrape-core/src/dom/document.rs`, `crates/scrape-core/src/dom/index.rs`
**Complexity**: medium

### T-DOM-010: DocumentIndex
**Context**: id and class maps.
**Spec reference**: [[spec#FR-DOM-023]], [[spec#FR-DOM-024]], [[spec#FR-DOM-025]]
**Acceptance criteria**:
- [x] first-by-id, all-by-id order, class dedupe, ASCII-whitespace split
**Dependencies**: T-DOM-009
**Files**: `crates/scrape-core/src/dom/index.rs`
**Complexity**: low

### T-DOM-011: Navigation and iterators
**Context**: Direct links plus six lazy iterators.
**Spec reference**: [[spec#FR-DOM-028]], [[spec#FR-DOM-029]]
**Acceptance criteria**:
- [x] children/ancestors/descendants/siblings semantics (document tests, `tests/navigation.rs`)
**Dependencies**: T-DOM-004
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: medium

### T-DOM-012: Element-only adapters
**Context**: `.elements()` via `element_iter!`.
**Spec reference**: [[spec#FR-DOM-030]]
**Acceptance criteria**:
- [x] six `test_*_elements` tests
**Dependencies**: T-DOM-003
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: low

### T-DOM-013: Seal transition
**Context**: `Queryable::seal()` to `Sealed`.
**Spec reference**: [[spec#FR-DOM-012]]
**Acceptance criteria**:
- [x] implemented and read-verified (no runtime test; see T-DOM-019 gap list)
**Dependencies**: T-DOM-009
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: low

### T-DOM-014: Compile-time mutation guard
**Context**: `compile_fail,E0599` doctest.
**Spec reference**: [[spec#FR-DOM-013]]
**Acceptance criteria**:
- [x] doctest on `DocumentImpl::build`
**Dependencies**: T-DOM-005
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: low

### T-DOM-015: Template contents side table
**Context**: Detached contents for `<template>`.
**Spec reference**: [[spec#FR-DOM-027]]
**Acceptance criteria**:
- [x] contents serialized, not selectable (`tests/issue_327_331.rs`)
**Dependencies**: T-DOM-008
**Files**: `crates/scrape-core/src/dom/document.rs`, `crates/scrape-core/src/serialize.rs`
**Complexity**: medium

### T-DOM-016: Node-type markers and exports
**Context**: sealed `NodeType` markers and root re-exports.
**Spec reference**: [[spec#FR-DOM-032]], [[spec#FR-DOM-033]]
**Acceptance criteria**:
- [x] markers ZST with names; re-exports present in `lib.rs`
**Dependencies**: T-DOM-001
**Files**: `crates/scrape-core/src/dom/node_type.rs`, `crates/scrape-core/src/dom/mod.rs`, `crates/scrape-core/src/lib.rs`
**Complexity**: low

### T-DOM-017: Enumeration APIs
**Context**: `get`, `len`, `is_empty`, `nodes`.
**Spec reference**: [[spec#FR-DOM-031]]
**Acceptance criteria**:
- [x] used by `parser/tests.rs` and `document_create_element`
**Dependencies**: T-DOM-006
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: low

### T-DOM-018: GAP unit tests for `insert_before`
**Context**: Only exercised indirectly through foster parenting.
**Spec reference**: [[spec#FR-DOM-017]]
**Acceptance criteria**:
- [ ] test insertion before first, middle child and parentless sibling
**Dependencies**: T-DOM-008
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: low

### T-DOM-019: GAP unit tests for `remove_from_parent`, `reparent_children`, `seal`
**Context**: No direct coverage.
**Spec reference**: [[spec#FR-DOM-012]], [[spec#FR-DOM-018]], [[spec#FR-DOM-019]]
**Acceptance criteria**:
- [ ] remove first/middle/last child restores sibling links
- [ ] reparent preserves order and empties source
- [ ] `seal()` retains root, nodes and index
**Dependencies**: T-DOM-008
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: low

### T-DOM-020: GAP exhaustive `TagId` round-trip and `is_tag`
**Context**: Only 14 of 112 tags tested.
**Spec reference**: [[spec#FR-DOM-008]], [[spec#FR-DOM-009]], [[spec#FR-DOM-005]]
**Acceptance criteria**:
- [ ] test iterates all variants 1..=112 and checks `from_name(as_str)` identity
- [ ] `is_tag` positive and negative cases
**Dependencies**: T-DOM-004
**Files**: `crates/scrape-core/src/dom/tag_id.rs`, `crates/scrape-core/src/dom/node.rs`
**Complexity**: low

### T-DOM-021: GAP guard against double-attach and cycles
**Status**: #378 made the mutators crate-private; the invalid-id criterion is still open.
**Context**: Public Building mutators accept already-attached nodes; `append_child` only debug-asserts ids.
**Spec reference**: [[spec#FR-DOM-016]], [[spec#9. Open Questions]]
**Acceptance criteria**:
- [x] decide: make mutators crate-private, or return `Result`, or document and assert
- [ ] release-mode behaviour for invalid ids defined and tested
**Dependencies**: T-DOM-008
**Files**: `crates/scrape-core/src/dom/document.rs`
**Complexity**: medium

### T-DOM-022: GAP hide synthetic `template-contents` nodes
**Context**: `len()`/`nodes()` expose the placeholder element.
**Spec reference**: [[spec#FR-DOM-027]], [[spec#FR-DOM-031]]
**Acceptance criteria**:
- [ ] either filter detached template roots from `nodes()` or document the behaviour
**Dependencies**: T-DOM-015
**Files**: `crates/scrape-core/src/dom/document.rs`, `crates/scrape-core/src/parser/sink.rs`
**Complexity**: low

### T-DOM-023: GAP remove deprecated `NodeKind::as_element_name` and "backward compatibility" alias comment
**Context**: Pre-1.0 policy removes obsolete constructs.
**Spec reference**: [[spec#9. Open Questions]]
**Acceptance criteria**:
- [x] method removed and CHANGELOG breaking note added, or retention justified
**Dependencies**: T-DOM-003
**Files**: `crates/scrape-core/src/dom/node.rs`, `crates/scrape-core/src/dom/document.rs`, `CHANGELOG.md`
**Complexity**: low

### T-DOM-024: GAP document `is_tag(TagId::Unknown)` semantics and TagId coverage
**Context**: Unknown matches every non-interned tag.
**Spec reference**: [[spec#FR-DOM-005]], [[spec#FR-DOM-008]]
**Acceptance criteria**:
- [ ] doc comment on `is_tag`/`TagId::Unknown` states the behaviour
- [ ] decide whether `svg`, `math` and other tags should be interned
**Dependencies**: T-DOM-004
**Files**: `crates/scrape-core/src/dom/tag_id.rs`, `crates/scrape-core/src/dom/node.rs`
**Complexity**: low

## Change gated-release-cli-records (2026-12-30)

### T-DOM-025: Cache the positions of state attributes
**Spec reference**: [[spec#FR-DOM-034]]
**Acceptance criteria**:
- [x] `Attributes::get` of the six names does not scan the list
**Files**: `dom/attributes.rs`
