---
tags: [sdd, tasks, soup-api]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[../product/SRS]]", "[[../query/tasks]]"]
---

# Soup API Tasks

## Progress

Implemented and verified: T-SOUP-001 to T-SOUP-014 (14 tasks, a few carry unchecked test-gap criteria). Open gap tasks: T-SOUP-030 to T-SOUP-036 (7 tasks).

```mermaid
graph LR
    T001[T-SOUP-001 Soup parse] --> T002[T-SOUP-002 config]
    T002 --> T003[T-SOUP-003 limits/strict]
    T001 --> T004[T-SOUP-004 fragments]
    T001 --> T005[T-SOUP-005 queries on Soup]
    T005 --> T006[T-SOUP-006 Tag basics]
    T006 --> T007[T-SOUP-007 navigation]
    T006 --> T008[T-SOUP-008 scoped queries]
    T006 --> T009[T-SOUP-009 serialize]
    T009 --> T010[T-SOUP-010 utils]
    T011[T-SOUP-011 Error]
    T012[T-SOUP-012 exports]
    T013[T-SOUP-013 fixtures]
    T009 --> T030[T-SOUP-030 raw text]
    T009 --> T031[T-SOUP-031 attr order]
    T001 --> T032[T-SOUP-032 from_file]
```

### T-SOUP-001: `Soup::parse` and `parse_with_config`
**Context**: lenient and fallible entry points.
**Spec**: [[spec#FR-SOUP-001]], [[spec#FR-SOUP-002]], [[spec#FR-SOUP-021]]
- [x] Blank input -> empty soup in both
- [x] Parse errors -> empty (lenient) / `Err` (configured)
- [x] Arena capacity heuristic tested
**Dependencies**: parser capability. **Files**: `crates/scrape-core/src/soup.rs`. **Complexity**: low

### T-SOUP-002: `SoupConfig` and builder
**Spec**: [[spec#FR-SOUP-003]], [[spec#FR-SOUP-004]]
- [x] Defaults 512/false/false/false
- [x] Builder fills unset options with defaults
**Dependencies**: none. **Files**: `soup.rs`. **Complexity**: low

### T-SOUP-003: Depth, strictness, whitespace, comments
**Spec**: [[spec#FR-SOUP-005]], [[spec#FR-SOUP-006]], [[spec#FR-SOUP-007]], [[spec#FR-SOUP-008]]
- [x] Depth enforcement incl. foster parenting and adoption agency
- [x] Strict-mode errors
- [x] Whitespace preservation rules and NBSP retention
- [x] Comment inclusion and root selection
**Dependencies**: T-SOUP-001. **Files**: `soup.rs`, `tests/acceptance_271.rs`, `tests/parse_regressions.rs`, `tests/issue_322.rs`, `tests/issue_batch_317.rs`. **Complexity**: medium

### T-SOUP-004: Fragment parsing
**Spec**: [[spec#FR-SOUP-010]], [[spec#FR-SOUP-011]], [[spec#FR-SOUP-012]], [[spec#FR-SOUP-013]]
- [x] Root finalized, indexed, parentless
- [x] Depth limit shared with documents
- [x] Template contents serialized
- [ ] Blank input with `parse_fragment_with_config` and non-body contexts tested (T-SOUP-033)
**Dependencies**: T-SOUP-001. **Files**: `soup.rs`, `tests/acceptance_269.rs`, `tests/issue_327_331.rs`. **Complexity**: medium

### T-SOUP-005: Query and extraction methods on `Soup`
**Spec**: [[spec#FR-SOUP-014]], [[spec#FR-SOUP-015]], [[spec#FR-SOUP-016]], [[spec#FR-SOUP-017]], [[spec#FR-SOUP-018]], [[spec#FR-SOUP-019]], [[spec#FR-SOUP-020]]
- [x] find/find_all/select/compiled variants, root, title, text, to_html
- [ ] Direct tests for `Soup::select_text`/`select_attr`
**Dependencies**: [[../query/tasks#T-QRY-005]]. **Files**: `soup.rs`. **Complexity**: low

### T-SOUP-006: `Tag` accessors
**Spec**: [[spec#FR-SOUP-022]], [[spec#FR-SOUP-023]], [[spec#FR-SOUP-024]], [[spec#FR-SOUP-025]], [[spec#FR-SOUP-026]], [[spec#FR-SOUP-027]]
- [x] Total over foreign ids
- [x] name/get/has_attr/attrs/classes/has_class/text/text_into/inner_html/outer_html
- [ ] Cross-document inequality test (T-SOUP-034)
**Dependencies**: T-SOUP-005. **Files**: `tag.rs`, `tests/acceptance_275.rs`. **Complexity**: low

### T-SOUP-007: Navigation
**Spec**: [[spec#FR-SOUP-028]], [[spec#FR-SOUP-029]], [[spec#FR-SOUP-030]], [[spec#FR-SOUP-031]]
- [x] Element-only parents/children/descendants/siblings
- [x] `closest` excludes self
**Dependencies**: T-SOUP-006. **Files**: `tag.rs`, `tests/navigation.rs`. **Complexity**: low

### T-SOUP-008: Scoped queries and direct-child filters
**Spec**: [[spec#FR-SOUP-032]], [[spec#FR-SOUP-033]], [[spec#FR-SOUP-034]]
- [x] `Tag::find*`, `select_*`, `text_nodes`, `children_by_name`, `children_by_class`
**Dependencies**: T-SOUP-006, [[../query/tasks#T-QRY-007]]. **Files**: `tag.rs`. **Complexity**: low

### T-SOUP-009: Serialization
**Spec**: [[spec#FR-SOUP-035]], [[spec#FR-SOUP-036]]
- [x] Elements, void elements, text, comments, template contents
- [ ] Trait provided methods (`serialize_html`, `serialize_inner`, `extract_text`) directly tested
**Dependencies**: T-SOUP-006. **Files**: `serialize.rs`. **Complexity**: low

### T-SOUP-010: Utilities
**Spec**: [[spec#FR-SOUP-037]], [[spec#FR-SOUP-038]]
- [x] `escape_text`, `escape_attr`, `is_void_element` tested
**Dependencies**: none. **Files**: `utils.rs`. **Complexity**: low

### T-SOUP-011: Error model
**Spec**: [[spec#FR-SOUP-039]], [[spec#FR-SOUP-040]], [[spec#FR-SOUP-041]]
- [x] Variants, Display, `From`, source chaining
- [x] `SourcePosition`/`SourceSpan`/`SpanContext`
- [ ] Streaming-gated constructors tested (belongs to streaming; noted for completeness)
**Dependencies**: none. **Files**: `error.rs`, `tests/acceptance_273.rs`, `tests/issue_batch_317.rs`. **Complexity**: low

### T-SOUP-012: Crate export surface
**Spec**: [[spec#FR-SOUP-042]]
- [x] Root re-exports as listed in the spec
- [x] Decide on exporting `SoupConfigBuilder` (T-SOUP-036)
**Dependencies**: all. **Files**: `lib.rs`. **Complexity**: low

### T-SOUP-013: Shared fixtures
**Spec**: [[spec#FR-SOUP-043]]
- [x] Rust runner covers all five suites
**Dependencies**: T-SOUP-005, T-SOUP-008. **Files**: `tests/integration/mod.rs`, `tests/shared/test_cases.json`. **Complexity**: low

### T-SOUP-014: Documentation examples
**Spec**: [[spec#NFR-USE-SOUP-001]]
- [x] Doc-tests across `lib.rs`, `soup.rs`, `tag.rs`
**Dependencies**: none. **Files**: `src/*.rs`. **Complexity**: low

## Gap and follow-up tasks

### T-SOUP-030: Do not escape raw-text element content
**Status**: resolved by #374.
**Context**: `serialize_node` escapes text inside `<script>`/`<style>` (`serialize.rs`).
- [x] Decision recorded; serializer emits raw text for `script`, `style` (and other raw-text elements)
- [x] Regression test for `<script>if(a<b){}</script>` round trip
- [x] `CHANGELOG.md` entry (behavior change)
**Dependencies**: T-SOUP-009. **Files**: `serialize.rs`. **Complexity**: low

### T-SOUP-031: Deterministic attribute order
**Status**: resolved by #351: source order is preserved.
**Context**: attributes live in a `HashMap`; output order varies.
- [x] Either preserve source order in the DOM or sort on serialization; document the choice
- [x] Test asserting exact multi-attribute `outer_html()`
**Dependencies**: T-SOUP-009, DOM capability. **Files**: `serialize.rs`, `dom/node.rs`. **Complexity**: medium

### T-SOUP-032: `from_file` coverage and configurability
- [ ] Tests for success, missing file (`Error::Io`), non-UTF-8 content
- [ ] Decide whether to add `from_file_with_config`
**Dependencies**: T-SOUP-001. **Files**: `soup.rs`. **Complexity**: low

### T-SOUP-033: Fragment test gaps
- [ ] Tests for blank input with `parse_fragment_with_config`, non-body contexts (`table`, `select`, `svg`)
**Dependencies**: T-SOUP-004. **Files**: `tests/`. **Complexity**: low

### T-SOUP-034: `Tag` equality across documents
- [ ] Test that tags with equal `NodeId` from different `Soup`s are not equal
**Dependencies**: T-SOUP-006. **Files**: `tag.rs`. **Complexity**: low

### T-SOUP-035: Documentation reconciliation
- [ ] `closest` rustdoc states it excludes the element itself
- [ ] `lib.rs` crate docs: remove "SIMD acceleration" claim or qualify it; replace "Full CSS selector support" with the real list ([[../query/tasks#T-QRY-036]]); `to_html` rustdoc states the doctype is dropped
**Dependencies**: none. **Files**: `lib.rs`, `tag.rs`, `soup.rs`. **Complexity**: low

### T-SOUP-036: Export `SoupConfigBuilder`
- [x] Re-export `SoupConfigBuilder` from the crate root (or return an opaque type) so `SoupConfig::builder()` is nameable
**Dependencies**: T-SOUP-012. **Files**: `lib.rs`. **Complexity**: low

## Change resource-bounds (2026-12-29)

### T-SOUP-037: Expose the parse limits on `SoupConfig` (#474)
**Spec reference**: [[spec#FR-SOUP-003]], [[spec#FR-SOUP-004]]
**Acceptance criteria**:
- [x] Fields, defaults and builder setters for `max_attributes` and `max_extra_nodes`
**Files**: `config.rs`, `soup.rs`
