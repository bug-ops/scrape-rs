---
tags: [sdd, tasks, streaming]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[../product/SRS]]"]
---

# Streaming HTML Parser Tasks

## Progress

Implemented and covered: T-STRM-001..009. Open gaps: T-STRM-010..015 (tests, docs, defects).

```mermaid
graph LR
    T1[T-STRM-001 config] --> T3[T-STRM-003 typestate core]
    T2[T-STRM-002 selectors] --> T3
    T3 --> T4[T-STRM-004 chunked write]
    T3 --> T5[T-STRM-005 handlers text/end]
    T4 --> T6[T-STRM-006 error poisoning]
    T3 --> T7[T-STRM-007 element API]
    T4 --> T8[T-STRM-008 sink output]
    T4 --> T9[T-STRM-009 stats]
    T7 --> T10[T-STRM-010 removal tests gap]
    T1 --> T11[T-STRM-011 strict tests gap]
    T9 --> T12[T-STRM-012 stats semantics gap]
    T3 --> T13[T-STRM-013 compile_fail gap]
    T4 --> T14[T-STRM-014 memory docs gap]
    T7 --> T15[T-STRM-015 ignore doctests gap]
```

### T-STRM-001: Streaming configuration
**Context**: `StreamingConfig` with builder and 1 MiB preallocation clamp.
**Spec reference**: [[spec#FR-STRM-001]], [[spec#FR-STRM-003]], [[spec#FR-STRM-004]]
**Acceptance criteria**:
- [x] Defaults 8192 / false (`config.rs` tests)
- [x] Builder sets both fields
- [x] Oversized buffer does not abort (`test_oversized_buffer_is_clamped`)
**Dependencies**: none
**Files**: `crates/scrape-core/src/streaming/config.rs`
**Complexity**: low

### T-STRM-002: Selector-scoped handler registration
**Context**: `on_element`, `on_text`, `on_end_tag`; invalid selectors rejected.
**Spec reference**: [[spec#FR-STRM-006]], [[spec#FR-STRM-007]]
**Acceptance criteria**:
- [x] Handlers stored in order (`test_register_multiple_handlers`)
- [x] `""`, `div[`, `:::` return `StreamingSelectorError` (`acceptance_270.rs`)
**Dependencies**: T-STRM-001
**Files**: `streaming/parser.rs`, `streaming/handlers.rs`
**Complexity**: low

### T-STRM-003: Typestate core
**Context**: `Idle -> Processing -> Finished`, sealed states, `Send` processor.
**Spec reference**: [[spec#FR-STRM-023]], [[spec#FR-STRM-024]], [[spec#FR-STRM-014]]
**Acceptance criteria**:
- [x] Transitions implemented (`test_state_transitions`)
- [x] `StreamingSoup<Processing>: Send` (`test_streaming_soup_processing_is_send`)
- [ ] Compile-fail tests prove misuse does not compile (see T-STRM-013)
**Dependencies**: T-STRM-001
**Files**: `streaming/parser.rs`
**Complexity**: medium

### T-STRM-004: Chunk-independent writing
**Context**: persistent rewriter handles split tokens.
**Spec reference**: [[spec#FR-STRM-010]], [[spec#FR-STRM-015]]
**Acceptance criteria**:
- [x] Split tag fires once (`acceptance_270.rs`)
- [x] Multi-chunk test (`test_streaming_multi_chunk`)
- [x] `write_all` success path (`test_write_all`)
- [ ] `write_all` stops at first error (not tested)
**Dependencies**: T-STRM-003
**Files**: `streaming/parser.rs`
**Complexity**: medium

### T-STRM-005: Text and end-tag handlers
**Context**: text chunks undecoded; end tags only for elements that have them.
**Spec reference**: [[spec#FR-STRM-008]], [[spec#FR-STRM-009]]
**Acceptance criteria**:
- [x] Text across chunks concatenates to `hello world`
- [x] End tag fires for matching elements only
- [x] Void element never reaches end-tag handler (`accept_458_streaming_holdout.rs` `test_on_end_tag_skips_void_and_implicitly_closed_elements`)
- [ ] Character references delivered undecoded (not tested)
**Dependencies**: T-STRM-003
**Files**: `streaming/parser.rs`
**Complexity**: medium

### T-STRM-006: Error propagation and poisoning
**Context**: handler errors returned unchanged; later calls fail with `InvalidStreamingState`.
**Spec reference**: [[spec#FR-STRM-012]], [[spec#FR-STRM-013]]
**Acceptance criteria**:
- [x] Own `Error` returned unchanged (`acceptance_270.rs`)
- [x] `write` and `end` after failure return `InvalidStreamingState`
**Dependencies**: T-STRM-004
**Files**: `streaming/parser.rs`
**Complexity**: medium

### T-STRM-007: Element API
**Context**: wrapper for read, attribute and content mutation.
**Spec reference**: [[spec#FR-STRM-019]], [[spec#FR-STRM-020]], [[spec#FR-STRM-021]]
**Acceptance criteria**:
- [x] `tag_name`, `get_attribute`, `set_attribute`, `remove_attribute` exercised
- [x] Six content mutators x `Text`/`Html` exercised
- [ ] `attributes()`, `has_attribute`, invalid `set_attribute` name untested
**Dependencies**: T-STRM-003
**Files**: `streaming/element.rs`, `tests/streaming.rs`
**Complexity**: medium

### T-STRM-008: Output sink
**Context**: rewritten bytes forwarded; default discards.
**Spec reference**: [[spec#FR-STRM-011]]
**Acceptance criteria**:
- [x] Sink receives rewritten bytes (`acceptance_270.rs`, `tests/streaming.rs`)
**Dependencies**: T-STRM-004
**Files**: `streaming/parser.rs`
**Complexity**: low

### T-STRM-009: Statistics
**Context**: bytes, element calls, text nodes.
**Spec reference**: [[spec#FR-STRM-016]], [[spec#FR-STRM-017]], [[spec#FR-STRM-018]]
**Acceptance criteria**:
- [x] Bytes accumulate across chunks (36 for three 12-byte chunks)
- [x] Element count matches selector specificity
- [x] Text-node count 1 for text split across chunks
**Dependencies**: T-STRM-004
**Files**: `streaming/parser.rs`
**Complexity**: low

### T-STRM-010: [gap] Test `remove` and `remove_and_keep_content`
**Context**: documented in `element.rs` but never exercised.
**Spec reference**: [[spec#FR-STRM-022]]
**Acceptance criteria**:
- [ ] Output of `<div><span>t</span></div>` with `remove_and_keep_content` on `div` is `<span>t</span>`
- [x] `remove` drops element and content (`streaming.rs` `test_streaming_edits_of_elements_without_an_end_tag`)
**Dependencies**: T-STRM-007
**Files**: `crates/scrape-core/tests/streaming.rs`
**Complexity**: low

### T-STRM-011: [gap] Define and test strict mode
**Context**: `strict_mode` is forwarded but unverified.
**Spec reference**: [[spec#FR-STRM-005]]
**Acceptance criteria**:
- [ ] Determine an input `lol_html` strict mode rejects
- [ ] Test asserts `HandlerError` from `write` or `end` and subsequent poisoning
**Dependencies**: T-STRM-001
**Files**: `crates/scrape-core/tests/streaming.rs`
**Complexity**: medium

### T-STRM-012: [gap] Clarify `elements_count` semantics
**Context**: counts handler invocations, so two handlers on one element count twice.
**Spec reference**: [[spec#FR-STRM-017]]
**Acceptance criteria**:
- [ ] Test pins the behavior (or semantics changed to unique elements, with CHANGELOG entry)
**Dependencies**: T-STRM-009
**Files**: `streaming/parser.rs`, `tests/streaming.rs`
**Complexity**: low

### T-STRM-013: [gap] Compile-fail tests for typestate
**Context**: lifecycle guarantee is only checked by the compiler on valid code.
**Spec reference**: [[spec#FR-STRM-023]]
**Acceptance criteria**:
- [ ] `write` on `Idle`, `on_element` on `Processing`, `stats` on `Processing` fail to compile (doc `compile_fail` or trybuild)
**Dependencies**: T-STRM-003
**Files**: `streaming/parser.rs` docs
**Complexity**: low

### T-STRM-014: [gap] Correct stale O(1) memory claims and add a memory test
**Context**: CHANGELOG Phase 18, `CLAUDE.md`, `.claude/rules/continuous-improvement.md` claim O(1); code docs say otherwise. CLI `--streaming` referenced in project rules does not exist.
**Spec reference**: [[spec#NFR-PERF-STRM-001]]
**Acceptance criteria**:
- [ ] Project docs corrected (via the owning agents)
- [ ] A test or bench asserts bounded growth for flat input and documents growth for deep nesting
**Dependencies**: T-STRM-004
**Files**: `CLAUDE.md`, `.claude/rules/continuous-improvement.md`, `benches/streaming_memory.rs`
**Complexity**: medium

### T-STRM-015: [gap] Make `StreamingConfig` / `StreamingElement` examples runnable
**Context**: ```` ```ignore ```` doc blocks violate the runnable doc-test rule.
**Spec reference**: NFR-USE-STRM-001
**Acceptance criteria**:
- [ ] Examples compile under `cargo test --doc --features streaming`
**Dependencies**: T-STRM-007
**Files**: `streaming/config.rs`, `streaming/element.rs`
**Complexity**: low

## Change url-encoding-streaming-handlers (2026-12-29)

### T-STRM-016: Keep room under a small memory limit (#454)
**Spec reference**: [[spec#FR-STRM-004]], [[spec#FR-STRM-027]]
**Acceptance criteria**:
- [x] A short document fits a 4096-byte limit
**Files**: `streaming/{parser,config}.rs`

### T-STRM-017: Share the decoded start tag (#455)
**Spec reference**: [[spec#FR-STRM-034]]
**Acceptance criteria**:
- [x] More registrations do not decode the element again
- [x] No regression against main in the perf probes
**Files**: `streaming/selector.rs`, `benches/streaming.rs`

### T-STRM-018: Match raw NUL values (#456)
**Spec reference**: [[spec#FR-STRM-034]]
**Acceptance criteria**:
- [x] Stream agrees with `Soup` for operands with U+FFFD
**Files**: `streaming/selector.rs`, `query/compiled.rs`

### T-STRM-019: Fuzz streaming setups (#457)
**Spec reference**: [[spec#FR-STRM-031]]
**Acceptance criteria**:
- [x] Byte 1 selects the setup; output and pass-through assertions hold in a local run without a crash
**Files**: `fuzz/fuzz_targets/streaming.rs`, `fuzz/seeds/streaming_fuzzer/`

### T-STRM-020: End tag view (#458)
**Spec reference**: [[spec#FR-STRM-036]]
**Acceptance criteria**:
- [x] `before` and `after` insert in the documented order
- [x] Void and implicitly closed elements never reach the handler
**Files**: `streaming/{element,parser}.rs`

### T-STRM-021: Pass-through handler (#459)
**Spec reference**: [[spec#FR-STRM-035]]
**Acceptance criteria**:
- [x] Runs once at the switch and appends between rewritten and unchanged output
- [x] A handler error fails the call and the stream
**Files**: `streaming/{document,parser}.rs`

## Change resolve-docs-charset-backlog (2026-12-29)

### T-STRM-022: Document and pin edits of elements without an end tag (#465)
**Spec reference**: [[spec#FR-STRM-037]]
**Acceptance criteria**:
- [x] Core, Node and book documentation state the behaviour
- [x] A test pins the output of every editing method
**Files**: `streaming/{element,detached}.rs`, `tests/streaming.rs`, `book/src/advanced/streaming.md`

## Change gated-release-cli-records (2026-12-30)

### T-STRM-023: Fail edits of elements without their own end tag (#470)
**Spec reference**: [[spec#FR-STRM-037]]
**Acceptance criteria**:
- [x] The six edits fail with `MissingEndTag` in core and all bindings
- [x] The name-only limit is pinned by a test and documented
- [x] Void and self-closing foreign elements stay allowed
**Files**: `streaming/{element,parser}.rs`, `error.rs`, binding tests and docs, `book/src/advanced/streaming.md`
