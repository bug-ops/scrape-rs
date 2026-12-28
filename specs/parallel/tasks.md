---
tags: [sdd, tasks, parallel]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[../product/SRS]]"]
---

# Parallel Batch Parsing Tasks

## Progress

Implemented and tested: T-PAR-001..004. Gaps: T-PAR-005..009. T-PAR-004 and T-PAR-005 are removed by #377.

```mermaid
graph LR
    T1[T-PAR-001 parse_batch] --> T2[T-PAR-002 order + sizes]
    T1 --> T3[T-PAR-003 configured results]
    T1 --> T4[T-PAR-004 owned variant]
    T3 --> T5[T-PAR-005 lenient variants gap]
    T3 --> T6[T-PAR-006 strict mode test gap]
    T2 --> T7[T-PAR-007 doc/claims gap]
    T1 --> T8[T-PAR-008 tracing test gap]
    T1 --> T9[T-PAR-009 panic test gap]
```

### T-PAR-001: Default batch parse
**Context**: Rayon map over `Soup::parse`.
**Spec reference**: [[spec#FR-PAR-001]], [[spec#FR-PAR-003]], [[spec#FR-PAR-007]]
**Acceptance criteria**:
- [x] Basic, complex, unicode, malformed, empty and single-document cases pass
**Dependencies**: none
**Files**: `crates/scrape-core/src/parallel/batch.rs`
**Complexity**: low

### T-PAR-002: Ordering, scale and concurrency
**Context**: results align with inputs; concurrent callers are safe.
**Spec reference**: [[spec#FR-PAR-002]], [[spec#FR-PAR-008]], [[spec#FR-PAR-009]]
**Acceptance criteria**:
- [x] 100 and 1000 document order tests
- [x] Mixed sizes
- [x] Four concurrent callers
- [x] 100 x 100 KB documents
**Dependencies**: T-PAR-001
**Files**: `crates/scrape-core/src/parallel/batch.rs`
**Complexity**: low

### T-PAR-003: Configured batch with per-document results
**Context**: `parse_batch_with_config` returns `Vec<ParseResult<Soup>>`.
**Spec reference**: [[spec#FR-PAR-004]]
**Acceptance criteria**:
- [x] Config applied (`preserve_whitespace`)
- [x] Failures isolated per slot in order (`acceptance_271.rs`)
**Dependencies**: T-PAR-001
**Files**: `src/parallel/batch.rs`, `tests/acceptance_271.rs`
**Complexity**: low

### T-PAR-004: Owned-string variant
**Context**: `parse_batch_owned`.
**Spec reference**: FR-PAR-005 (removed)
**Status**: removed by #377: `parse_batch_owned` no longer exists.
**Acceptance criteria**:
- [x] Returns texts One, Two, Three in order
**Dependencies**: T-PAR-001
**Files**: `src/parallel/batch.rs`
**Complexity**: low

### T-PAR-005: [gap] Resolve silent error swallowing in lenient variants
**Context**: `parse_batch`/`parse_batch_owned` map failures to empty soups; inconsistent with the configured variant.
**Spec reference**: FR-PAR-006 (removed)
**Status**: removed by #377: `parse_batch` and `parse_batch_owned` no longer exist, so no variant swallows errors; the criteria below are moot.
**Acceptance criteria**:
- [ ] Decision recorded (keep lenient with docs, or return results); breaking change noted in CHANGELOG if changed
- [ ] Test covering a default-depth overflow document
**Dependencies**: T-PAR-003
**Files**: `src/parallel/batch.rs`, `src/soup.rs`
**Complexity**: medium

### T-PAR-006: [gap] Strengthen configured-batch tests
**Context**: `test_parse_batch_with_config_max_depth` asserts length only; strict mode per slot untested.
**Spec reference**: [[spec#FR-PAR-004]]
**Acceptance criteria**:
- [ ] Weak test asserts `Err(MaxDepthExceeded)` at the deep slot or is removed as redundant
- [ ] Strict-mode failure reported at its own index
- [ ] Index-4 empty document result asserted in the malformed test
**Dependencies**: T-PAR-003
**Files**: `src/parallel/batch.rs`
**Complexity**: low

### T-PAR-007: [gap] Correct documentation claims
**Context**: unverified "3.5-4x" / "near-linear" speedup; `parallel/mod.rs` shows version `0.1`; doc examples never run.
**Spec reference**: [[spec#NFR-PERF-PAR-001]]
**Acceptance criteria**:
- [ ] Speedup wording softened or backed by bench output
- [ ] Version in module docs matches the workspace
- [ ] Doc examples call their `example()` function or drop the wrapper
**Dependencies**: T-PAR-001
**Files**: `src/parallel/mod.rs`, `src/parallel/batch.rs`
**Complexity**: low

### T-PAR-008: [gap] Test the tracing span
**Context**: span and debug event have no test.
**Spec reference**: [[spec#FR-PAR-010]]
**Acceptance criteria**:
- [ ] Test with a capturing subscriber sees `parse_batch` span with `documents` field
**Dependencies**: T-PAR-001
**Files**: `src/parallel/batch.rs`
**Complexity**: medium

### T-PAR-009: [gap] Panic propagation and binding parity
**Context**: Rayon propagates panics; bindings differ on thread control and config (Python `n_threads`, Node no threads, WASM sequential).
**Spec reference**: [[spec#NFR-REL-PAR-001]]
**Acceptance criteria**:
- [ ] Test documents panic behavior (or confirms none can occur)
- [ ] Binding parity decision recorded
**Dependencies**: T-PAR-001
**Files**: `src/parallel/batch.rs`, `crates/scrape-node/src/batch.rs`, `crates/scrape-wasm/src/lib.rs`
**Complexity**: medium
