---
tags: [sdd, tasks, query]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[../product/SRS]]", "[[../soup-api/tasks]]"]
---

# Query Engine Tasks

## Progress

Implemented and verified: T-QRY-001 to T-QRY-017 (17 tasks). Open gap tasks: T-QRY-030 to T-QRY-036 (7 tasks), all unchecked criteria are recommended follow-ups, not regressions.

```mermaid
graph LR
    T001[T-QRY-001 selector impl] --> T002[T-QRY-002 compile]
    T001 --> T003[T-QRY-003 grammar]
    T001 --> T004[T-QRY-004 case rules]
    T002 --> T005[T-QRY-005 find]
    T005 --> T006[T-QRY-006 fast path]
    T005 --> T007[T-QRY-007 scoped]
    T005 --> T008[T-QRY-008 extraction]
    T005 --> T009[T-QRY-009 explain]
    T009 --> T010[T-QRY-010 specificity]
    T011[T-QRY-011 filter]
    T012[T-QRY-012 text iter]
    T013[T-QRY-013 QueryError]
    T003 --> T030[T-QRY-030 pseudo-class tests]
    T010 --> T031[T-QRY-031 specificity gap]
    T009 --> T032[T-QRY-032 dead hints]
```

### T-QRY-001: Adapt the arena DOM to `selectors`
**Context**: `ScrapeSelector`, `CssString`, `CssLocalName`, `ElementWrapper` implement `SelectorImpl`/`Element`.
**Spec**: [[spec#FR-QRY-004]], [[spec#FR-QRY-010]]
- [x] Element traversal (parent, prev/next sibling, first child) skips non-elements
- [x] Pointer-plus-id equality across documents
- [x] Matching tests for tag, class, id, attributes, combinators, nth-child, not (`selector.rs`)
**Dependencies**: none. **Files**: `crates/scrape-core/src/query/selector.rs`. **Complexity**: high

### T-QRY-002: Selector compilation
**Spec**: [[spec#FR-QRY-001]], [[spec#FR-QRY-002]], [[spec#FR-QRY-003]]
- [x] `compile`/`compile_selector` return errors for invalid input
- [x] `source()` preserved, `Clone` works
- [x] Sanitized position message
**Dependencies**: T-QRY-001. **Files**: `query/compiled.rs`, `query/selector.rs`. **Complexity**: low

### T-QRY-003: Grammar restrictions
**Spec**: [[spec#FR-QRY-005]], [[spec#FR-QRY-006]]
- [x] Unknown pseudo-class rejected (`test_invalid_pseudo_class`)
- [x] `:link`/`:any-link` implemented in code
- [x] `:link`/`:any-link`/`:is`/`:where`/`:has` behavior covered by tests (see T-QRY-030)
**Dependencies**: T-QRY-001. **Files**: `query/selector.rs`. **Complexity**: low

### T-QRY-004: Case-sensitivity rules
**Spec**: [[spec#FR-QRY-007]], [[spec#FR-QRY-008]], [[spec#FR-QRY-009]]
- [x] Class/id case-sensitive (`test_full_matcher_preserves_id_and_class_case`)
- [x] Class tokenization on ASCII whitespace only (`acceptance_274`)
- [x] Type and attribute names folded to ASCII lowercase (verified by reading `CssLocalName`, `has_local_name`, `attr_matches`)
- [ ] Test for type-name and attribute-name case folding (T-QRY-030)
**Dependencies**: T-QRY-001. **Files**: `query/selector.rs`. **Complexity**: medium

### T-QRY-005: `find` and `find_all`
**Spec**: [[spec#FR-QRY-013]], [[spec#FR-QRY-014]], [[spec#FR-QRY-021]], [[spec#FR-QRY-037]]
- [x] Document order, root included, empty document handled
- [x] Invalid selector returns `Err`, no match returns `Ok(None)`/empty
- [x] Shared `SelectorCaches`
**Dependencies**: T-QRY-002. **Files**: `query/find.rs`. **Complexity**: medium

### T-QRY-006: Indexed fast path
**Spec**: [[spec#FR-QRY-015]], [[spec#FR-QRY-016]], [[spec#FR-QRY-017]]
- [x] Strict plain-identifier detection (`test_is_plain_identifier`)
- [x] Parity with full matcher for duplicates, repeated tokens, templates, foster parenting
- [x] Invalid and escaped identifiers fall back
**Dependencies**: T-QRY-005. **Files**: `query/find.rs`, `dom/index.rs`. **Complexity**: medium

### T-QRY-007: Scoped and compiled searches
**Spec**: [[spec#FR-QRY-018]], [[spec#FR-QRY-020]]
- [x] Proper descendants only, document order
- [x] Compiled variants match string variants
- [ ] Test that ancestors outside the scope take part in combinator matching ([[spec#FR-QRY-019]], T-QRY-033)
**Dependencies**: T-QRY-005. **Files**: `query/find.rs`. **Complexity**: low

### T-QRY-008: Text and attribute extraction
**Spec**: [[spec#FR-QRY-022]], [[spec#FR-QRY-023]], [[spec#FR-QRY-024]]
- [x] `select_text`, `select_attr`, `_within` variants
- [x] Error and no-match behavior
**Dependencies**: T-QRY-005. **Files**: `query/extraction.rs`. **Complexity**: low

### T-QRY-009: Selector explanation
**Spec**: [[spec#FR-QRY-029]], [[spec#FR-QRY-032]], [[spec#FR-QRY-033]], [[spec#FR-QRY-034]]
- [x] Structure derived from parsed components (not string scans)
- [x] Hints for universal, depth, indexed id, caching, descendant note
- [x] `explain_with_document` estimated matches (doc example in `book/src/intermediate/compiled-selectors.md`)
- [ ] Full output of `format()` asserted (only header lines are)
**Dependencies**: T-QRY-005. **Files**: `query/explain.rs`. **Complexity**: medium

### T-QRY-010: Specificity
**Spec**: [[spec#FR-QRY-030]], [[spec#FR-QRY-031]]
- [x] `Specificity` ordering, `value`, `display`
- [x] ids/classes/elements counting for id, class, attribute, type
- [x] Structural pseudo-classes counted (see T-QRY-031)
**Dependencies**: T-QRY-009. **Files**: `query/specificity.rs`, `query/explain.rs`. **Complexity**: low

### T-QRY-011: Attribute `Filter`
**Spec**: [[spec#FR-QRY-025]], [[spec#FR-QRY-026]], [[spec#FR-QRY-027]], [[spec#FR-QRY-028]]
- [x] Builder, matching, `is_empty`, `find_by_filter`, `find_first_by_filter`
**Dependencies**: none. **Files**: `query/filter.rs`. **Complexity**: low

### T-QRY-012: Text node iterator
**Spec**: [[spec#FR-QRY-035]]
- [x] Depth-first order, comments skipped, unknown id yields nothing
**Dependencies**: none. **Files**: `query/text.rs`. **Complexity**: low

### T-QRY-013: `QueryError`
**Spec**: [[spec#FR-QRY-036]]
- [x] Display, span/line/column accessors, `non_exhaustive`
- [x] Conversion into `scrape_core::Error::Query` (`issue_batch_317::test_query_error_converts_into_error`)
**Dependencies**: none. **Files**: `query/error.rs`. **Complexity**: low

### T-QRY-014: `:empty` and `:root`
**Spec**: [[spec#FR-QRY-011]], [[spec#FR-QRY-012]]
- [x] `:empty` ignores ASCII whitespace and comments, counts non-ASCII whitespace
- [ ] `:root` has a test (T-QRY-030)
**Dependencies**: T-QRY-001. **Files**: `query/selector.rs`. **Complexity**: low

### T-QRY-015: Public surface
**Spec**: [[spec#FR-QRY-038]]
- [x] `query/mod.rs` re-exports match the spec; internals are `pub(crate)`
**Dependencies**: all. **Files**: `query/mod.rs`, `lib.rs`. **Complexity**: low

### T-QRY-016: Shared cross-binding fixtures (selectors)
**Spec**: [[spec#SC-QRY-006]]
- [x] Rust runner executes `selectors` and `scoped_queries` suites (`tests/integration/mod.rs`)
**Dependencies**: T-QRY-005. **Files**: `tests/integration/mod.rs`, `tests/shared/test_cases.json`. **Complexity**: low

### T-QRY-017: Documentation examples
**Spec**: [[spec#NFR-USE-QRY-001]]
- [x] Doc-tests in `compiled.rs`, `find.rs`, `extraction.rs`, `filter.rs`, `mod.rs`
**Dependencies**: none. **Files**: `query/*.rs`. **Complexity**: low

## Gap and follow-up tasks

### T-QRY-030: Test the untested grammar
**Context**: no test covers `:link`, `:any-link`, `:root`, `*-of-type`, `:only-child`, the `i` attribute flag, type-name/attribute-name case folding, or rejection of `:is/:where/:has/::before`.
**Spec**: [[spec#FR-QRY-005]], [[spec#FR-QRY-006]], [[spec#FR-QRY-007]], [[spec#FR-QRY-008]], [[spec#FR-QRY-012]]
- [ ] Tests added for each listed item
**Dependencies**: T-QRY-003. **Files**: `crates/scrape-core/tests/` (new acceptance file). **Complexity**: low

### T-QRY-031: Specificity ignores structural pseudo-classes
**Context**: `calculate_specificity` has no arm for `FirstChild`, `Nth*`, `Empty`, `Root`, etc.; `:not` is +1 flat; `Is/Where/Has` arms are unreachable (`query/explain.rs`).
- [x] Decision recorded (fix to CSS rules or document the deviation)
- [x] Test asserts `li:first-child` specificity
**Dependencies**: T-QRY-010. **Files**: `query/explain.rs`. **Complexity**: low

### T-QRY-032: Dead `OptimizationHint` variants
**Context**: `UseIdSelector` and `PreferChildCombinator` are never emitted.
- [x] Emit them or remove them (breaking change entry in `CHANGELOG.md` if removed)
**Dependencies**: T-QRY-009. **Files**: `query/explain.rs`. **Complexity**: low

### T-QRY-033: Document and test scoped-search semantics
- [ ] rustdoc of `find_within`/`Tag::find` states that ancestors outside the scope take part in matching
- [ ] Test `div.find("body span")`-style selector
**Dependencies**: T-QRY-007. **Files**: `query/find.rs`, `tag.rs`. **Complexity**: low

### T-QRY-034: De-flake timing tests
- [ ] Replace wall-clock assertions in `explain.rs::test_explain_under_1ms` and `phase19_edge_cases.rs` performance tests with benchmarks (criterion) or generous bounds
**Dependencies**: none. **Files**: `query/explain.rs`, `tests/phase19_edge_cases.rs`. **Complexity**: low

### T-QRY-035: Selector error text and positions
**Context**: duplicated "invalid selector" prefix; `span` always `None` for parser errors.
- [x] Message deduplicated or span populated from `cssparser::SourceLocation`
- [x] Test asserts exact `Display`
**Dependencies**: T-QRY-002. **Files**: `query/selector.rs`, `query/error.rs`. **Complexity**: low

### T-QRY-036: Docs for supported selectors
- [x] `query/mod.rs` table and the book list `:link`, `:any-link`, `:root`, `*-of-type`, `:only-child`, `:is`, `:where` and `:has`
**Dependencies**: T-QRY-030. **Files**: `crates/scrape-core/src/query/mod.rs`, `book/src/intermediate/selectors.md`, `book/src/reference/selector-support.md`. **Complexity**: low

## Change resource-bounds (2026-12-29)

### T-QRY-037: Linear matching of combinators and counting pseudo-classes (#474)
**Spec reference**: [[spec#FR-QRY-046]]
**Acceptance criteria**:
- [x] Step counts grow with the number of elements only (`matcher.rs` tests)
- [x] The matcher agrees with matching one element at a time (differential test)
**Files**: `query/{matcher,find,selector}.rs`, `tag.rs`

### T-QRY-038: Limit combinators per selector string (#474)
**Spec reference**: [[spec#FR-QRY-047]]
**Acceptance criteria**:
- [x] 257 combinators are `InvalidSelector`; 256 match on a 1 MiB stack
**Files**: `query/selector.rs`

## Change gated-release-cli-records (2026-12-30)

### T-QRY-039: Linear `:has()` and `of S` within one query
**Spec reference**: [[spec#FR-QRY-040]], [[spec#FR-QRY-046]]
**Acceptance criteria**:
- [x] Step counts grow with the number of elements
- [x] Results agree with matching one element at a time
- [x] 256 combinators inside `:has()` match on a small stack
- [x] Rustdoc, README and book state the costs that remain
**Files**: `query/matcher.rs`, `query/selector.rs`, `book/src/intermediate/selectors.md`, `book/src/advanced/performance.md`
