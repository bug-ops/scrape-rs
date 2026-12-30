---
tags:
  - sdd
  - tasks
  - parser
created: 2026-12-20
status: reverse-engineered
related:
  - "[[spec]]"
  - "[[plan]]"
  - "[[../dom/tasks]]"
  - "[[../product/SRS]]"
---

# Parser Tasks

## Progress

T-PARSE-001..020 describe implemented, confirmed behaviour (checked). T-PARSE-021..028 are gaps and follow-ups (unchecked).

```mermaid
flowchart LR
    T001 --> T002 --> T003
    T003 --> T004 --> T005
    T004 --> T006 --> T007
    T004 --> T008 --> T009
    T004 --> T010 --> T011
    T004 --> T012
    T004 --> T013 --> T014
    T003 --> T015 --> T016
    T015 --> T017
    T001 --> T018 --> T019
    T004 --> T020
    T005 --> T021
    T018 --> T022
    T018 --> T023
    T004 --> T024
    T015 --> T025
    T004 --> T026
    T013 --> T027
    T020 --> T028
```

### T-PARSE-001: Parser trait and Html5everParser
**Context**: Sealed trait, unit-struct implementation.
**Spec reference**: [[spec#FR-PARSE-001]], [[spec#FR-PARSE-002]], [[spec#FR-PARSE-003]], [[spec#FR-PARSE-004]]
**Acceptance criteria**:
- [x] `parse` uses default config and rejects blank input with `EmptyInput`
- [x] `parse_with_config_and_capacity` forwards to `parse_html_document`
**Dependencies**: none
**Files**: `crates/scrape-core/src/parser/mod.rs`, `crates/scrape-core/src/parser/html5.rs`
**Complexity**: low

### T-PARSE-002: ParseConfig
**Context**: Four options, `non_exhaustive`, defaults.
**Spec reference**: [[spec#FR-PARSE-005]]
**Acceptance criteria**:
- [x] defaults 512/false/false/false (`strict_mode` default confirmed by code reading, not asserted by test)
**Dependencies**: T-PARSE-001
**Files**: `crates/scrape-core/src/parser/mod.rs`
**Complexity**: low

### T-PARSE-003: ASCII whitespace definition
**Context**: `is_html_whitespace` via `trim_ascii`.
**Spec reference**: [[spec#FR-PARSE-006]]
**Acceptance criteria**:
- [x] NBSP and U+3000 kept as content (`tests/issue_batch_317.rs`)
**Dependencies**: T-PARSE-002
**Files**: `crates/scrape-core/src/parser/mod.rs`
**Complexity**: low

### T-PARSE-004: DocBuilderSink skeleton
**Context**: `TreeSink` into `DocumentImpl<Building>`, `finish_document`.
**Spec reference**: [[spec#FR-PARSE-008]], [[spec#FR-PARSE-009]], [[spec#FR-PARSE-026]]
**Acceptance criteria**:
- [x] elements, attributes, sibling links built correctly (`test_parse_sibling_relationships`, `test_parse_preserves_attributes`)
- [x] first top-level element becomes root
**Dependencies**: T-PARSE-003, DOM [[../dom/tasks#T-DOM-008]]
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: high

### T-PARSE-005: Text coalescing
**Context**: Merge consecutive character chunks.
**Spec reference**: [[spec#FR-PARSE-011]]
**Acceptance criteria**:
- [x] `test_text_coalescing_in_h1`
**Dependencies**: T-PARSE-004
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: medium

### T-PARSE-006: Whitespace policy
**Context**: Drop blank text by default, keep with `preserve_whitespace`.
**Spec reference**: [[spec#FR-PARSE-012]], [[spec#FR-PARSE-013]]
**Acceptance criteria**:
- [x] `test_parse_skips_whitespace_text`, `test_parse_preserves_whitespace_when_configured`
**Dependencies**: T-PARSE-004
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: medium

### T-PARSE-007: Whitespace run state machine
**Context**: `pending_blank`, `blank_before_table`, foster parenting.
**Spec reference**: [[spec#FR-PARSE-014]], [[spec#FR-PARSE-036]]
**Acceptance criteria**:
- [x] all of `tests/issue_322.rs` including the linear-time test
**Dependencies**: T-PARSE-006
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: high

### T-PARSE-008: Comment policy
**Context**: `include_comments`, phantom handles, leading/trailing comments.
**Spec reference**: [[spec#FR-PARSE-021]], [[spec#FR-PARSE-022]], [[spec#FR-PARSE-023]]
**Acceptance criteria**:
- [x] `parser/tests.rs` comment tests, `test_leading_comment_does_not_become_root`, `test_comments_after_root_are_kept`
**Dependencies**: T-PARSE-004
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: medium

### T-PARSE-009: Comment/text independence
**Context**: `skip_comment` ends text runs.
**Spec reference**: [[spec#FR-PARSE-023]]
**Acceptance criteria**:
- [x] `test_text_does_not_depend_on_include_comments`
**Dependencies**: T-PARSE-008, T-PARSE-007
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: medium

### T-PARSE-010: Depth limit
**Context**: Node dropped and parse failed when deeper than `max_depth`.
**Spec reference**: [[spec#FR-PARSE-015]], [[spec#FR-PARSE-018]]
**Acceptance criteria**:
- [x] exact boundary tested (`assert_depth`), zero depth tested
**Dependencies**: T-PARSE-004
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: medium

### T-PARSE-011: Depth recalculation on moves
**Context**: Foster parenting, adoption agency, reparent, template contents.
**Spec reference**: [[spec#FR-PARSE-016]], [[spec#FR-PARSE-017]]
**Acceptance criteria**:
- [x] foster-parented boundary and adoption bypass tests
**Dependencies**: T-PARSE-010
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: high

### T-PARSE-012: Strict mode
**Context**: First html5ever error becomes `MalformedHtml`.
**Spec reference**: [[spec#FR-PARSE-019]], [[spec#FR-PARSE-020]]
**Acceptance criteria**:
- [x] stray end tag rejected in strict, accepted otherwise
- [x] well-formed document with doctype accepted in strict
**Dependencies**: T-PARSE-004
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: medium

### T-PARSE-013: Template contents
**Context**: Detached contents node, `SinkHandle::Template`.
**Spec reference**: [[spec#FR-PARSE-025]]
**Acceptance criteria**:
- [x] `tests/issue_327_331.rs` template tests
**Dependencies**: T-PARSE-004, DOM [[../dom/tasks#T-DOM-015]]
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: medium

### T-PARSE-014: Fragment parsing core
**Context**: `parse_fragment_impl`, context element, blank rejection.
**Spec reference**: [[spec#FR-PARSE-027]]
**Acceptance criteria**:
- [x] fragment unit tests (empty, whitespace, contexts, nested, malformed, attributes)
**Dependencies**: T-PARSE-004
**Files**: `crates/scrape-core/src/parser/fragment.rs`, `crates/scrape-core/src/parser/sink.rs`
**Complexity**: medium

### T-PARSE-015: Fragment root normalisation and filtering
**Context**: `finish_fragment`.
**Spec reference**: [[spec#FR-PARSE-028]], [[spec#FR-PARSE-029]]
**Acceptance criteria**:
- [x] single element is root, parentless and indexed (#269, #318)
- [x] excluded-comment-only fragment has no root
**Dependencies**: T-PARSE-014
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: medium

### T-PARSE-016: Fragment depth budget
**Context**: `root_depth` 1 for `html`, else 2.
**Spec reference**: [[spec#FR-PARSE-030]]
**Acceptance criteria**:
- [x] `test_fragment_and_document_share_depth_limit` across five contexts
**Dependencies**: T-PARSE-015, T-PARSE-010
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: low

### T-PARSE-017: Soup-level blank/error mapping
**Context**: Blank input gives an empty document; `Soup::parse` hides errors.
**Spec reference**: [[spec#FR-PARSE-007]]
**Acceptance criteria**:
- [x] `test_parse_with_config_blank_input_is_an_empty_document`
**Dependencies**: T-PARSE-001
**Files**: `crates/scrape-core/src/soup.rs`
**Complexity**: low

### T-PARSE-018: ParseError type
**Context**: Five variants, Display, accessors.
**Spec reference**: [[spec#FR-PARSE-031]], [[spec#FR-PARSE-032]]
**Acceptance criteria**:
- [x] Display strings and position formatting tested
**Dependencies**: none
**Files**: `crates/scrape-core/src/parser/error.rs`
**Complexity**: low

### T-PARSE-019: Error wrapper and location types
**Context**: `Error::Parse` with `source()`, `SourceSpan`, `SpanContext`.
**Spec reference**: [[spec#FR-PARSE-033]], [[spec#FR-PARSE-034]]
**Acceptance criteria**:
- [x] `test_error_from_parse_error_keeps_the_source`, span context tests
**Dependencies**: T-PARSE-018
**Files**: `crates/scrape-core/src/error.rs`
**Complexity**: low

### T-PARSE-020: Unrepresented constructs and MathML flag
**Context**: PIs, doctype dropped; annotation-xml integration points tracked.
**Spec reference**: [[spec#FR-PARSE-024]], [[spec#FR-PARSE-035]]
**Acceptance criteria**:
- [x] implemented and read-verified (no test; see T-PARSE-024)
**Dependencies**: T-PARSE-004
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: low

### T-PARSE-021: GAP strict-mode missing-doctype test
**Context**: Docs and CHANGELOG promise rejection; nothing asserts it.
**Spec reference**: [[spec#FR-PARSE-019]]
**Acceptance criteria**:
- [ ] test: `Soup::parse_with_config("<p>x</p>", strict)` returns `MalformedHtml`
- [ ] test: same with `<!DOCTYPE html>` prefix succeeds
- [ ] decide and test fragment behaviour in strict mode
**Dependencies**: T-PARSE-012
**Files**: `crates/scrape-core/tests/acceptance_271.rs`
**Complexity**: low

### T-PARSE-022: GAP populate or remove error spans
**Context**: `span` always `None`; `line()`/`column()`/`span_context()` unreachable from real parses.
**Spec reference**: [[spec#FR-PARSE-032]]
**Acceptance criteria**:
- [x] either map html5ever errors and depth overflows to `SourceSpan` or remove the dead API and Display suffix
**Dependencies**: T-PARSE-018
**Files**: `crates/scrape-core/src/parser/sink.rs`, `crates/scrape-core/src/parser/error.rs`, `crates/scrape-core/src/error.rs`
**Complexity**: high

### T-PARSE-023: GAP remove `ParseError::EncodingError`
**Context**: Never constructed; breaking change under `#[non_exhaustive]` still needs a CHANGELOG entry.
**Spec reference**: [[spec#FR-PARSE-031]]
**Acceptance criteria**:
- [x] variant removed or a producer added; CHANGELOG updated
**Dependencies**: T-PARSE-018
**Files**: `crates/scrape-core/src/parser/error.rs`, `CHANGELOG.md`
**Complexity**: low

### T-PARSE-024: GAP tests for attributes, namespaces, MathML
**Context**: `add_attrs_if_missing`, `ns:local` keys, `mathml_annotation_xml_integration_point` untested.
**Spec reference**: [[spec#FR-PARSE-009]], [[spec#FR-PARSE-010]], [[spec#FR-PARSE-035]]
**Acceptance criteria**:
- [ ] `<html a=1><html a=2 b=3>` yields `a=1 b=3`
- [x] SVG `xlink:href` attribute key asserted
- [ ] `<math><annotation-xml encoding="text/html"><div>` keeps HTML parsing inside
**Dependencies**: T-PARSE-004
**Files**: `crates/scrape-core/tests/parse_regressions.rs`
**Complexity**: low

### T-PARSE-025: GAP replace panic in `get_template_contents`
**Context**: `panic!` on a non-template handle violates the no-panic rule.
**Spec reference**: [[spec#NFR-REL-PARSE-001]]
**Acceptance criteria**:
- [ ] return `SinkHandle::Phantom` or an `expect`-ed invariant with documented reason
**Dependencies**: T-PARSE-013
**Files**: `crates/scrape-core/src/parser/sink.rs`
**Complexity**: low

### T-PARSE-026: GAP pin multi-root fragment container
**Context**: Unit test comment is stale and assertion vacuous.
**Spec reference**: [[spec#FR-PARSE-028]]
**Acceptance criteria**:
- [ ] test asserts the root name and children of `parse_fragment("<span>A</span><span>B</span>")`
- [ ] stale comment in `fragment.rs` corrected
**Dependencies**: T-PARSE-015
**Files**: `crates/scrape-core/src/parser/fragment.rs`
**Complexity**: low

### T-PARSE-027: GAP strengthen weak tests
**Context**: `test_parse_malformed_html_no_panic` is always true; `test_parse_unicode_content` has no Unicode; default-config test omits `strict_mode`.
**Spec reference**: [[spec#FR-PARSE-005]], [[spec#FR-PARSE-020]]
**Acceptance criteria**:
- [ ] real assertions or removal of redundant tests
**Dependencies**: T-PARSE-002
**Files**: `crates/scrape-core/src/parser/tests.rs`
**Complexity**: low

### T-PARSE-028: GAP fragment context coverage and capacity API
**Context**: `tbody`/`table`/`tr`/`select` contexts documented for fragments assert only that a root exists; `parse_with_config_and_capacity` has no direct test.
**Spec reference**: [[spec#FR-PARSE-004]], [[spec#FR-PARSE-027]]
**Acceptance criteria**:
- [ ] tests that `tr` is found for `tbody`, `td` for `tr`, `option` for `select`
- [ ] capacity 0 and large capacity both parse correctly
**Dependencies**: T-PARSE-014
**Files**: `crates/scrape-core/src/parser/fragment.rs`, `crates/scrape-core/src/parser/tests.rs`
**Complexity**: low

## Change resource-bounds (2026-12-29)

### T-PARSE-029: Attribute and node limits with early stop (#474)
**Spec reference**: [[spec#FR-PARSE-041]], [[spec#FR-PARSE-042]], [[spec#FR-PARSE-043]]
**Acceptance criteria**:
- [x] `max_attributes` and `max_extra_nodes` reject with `TooManyAttributes` and `TooManyNodes`
- [x] Parsing stops at the first passed limit, which wins over strict errors
- [x] Piecewise parsing builds the same document as whole-input parsing (`limit_tests.rs`)
**Files**: `parser/{feed,sink,error,limit_tests}.rs`, `config.rs`

### T-PARSE-030: Parse time independent of distinct tag names; keep inner U+FEFF (#474)
**Spec reference**: [[spec#FR-PARSE-044]], [[spec#FR-PARSE-045]]
**Acceptance criteria**:
- [x] Names of closed elements are released
- [x] Only a leading U+FEFF is dropped
**Files**: `parser/{feed,sink}.rs`

## Change gated-release-cli-records (2026-12-30)

### T-PARSE-031: Do not count CDATA text of foreign content as tags (#475)
**Spec reference**: [[spec#FR-PARSE-041]]
**Acceptance criteria**:
- [x] A document with tag-like text in a CDATA section is accepted
- [x] A tag over the limit after `]]>` is still rejected
**Files**: `parser/feed.rs`, `parser/limit_tests.rs`
