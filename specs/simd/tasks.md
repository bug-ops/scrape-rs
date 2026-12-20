---
tags: [sdd, tasks, simd]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[../product/SRS]]"]
---

# SIMD Helpers Tasks

## Progress

Implemented and tested: T-SIMD-001..005. Gaps: T-SIMD-006..010.

```mermaid
graph LR
    T1[T-SIMD-001 scanners] --> T5[T-SIMD-005 feature gate + consumers]
    T2[T-SIMD-002 text search] --> T5
    T3[T-SIMD-003 class helpers] --> T5
    T4[T-SIMD-004 simd_impl] --> T8[T-SIMD-008 label review gap]
    T5 --> T9[T-SIMD-009 optional memchr gap]
    T1 --> T7[T-SIMD-007 property parity gap]
    T6[T-SIMD-006 doctests gap]
    T10[T-SIMD-010 stale docs gap]
```

### T-SIMD-001: Byte scanners
**Context**: `memchr` wrappers plus loop-based `find_close_tag`/`find_self_close`.
**Spec reference**: [[spec#FR-SIMD-001]], [[spec#FR-SIMD-002]], [[spec#FR-SIMD-003]], [[spec#FR-SIMD-004]], [[spec#FR-SIMD-005]], [[spec#FR-SIMD-006]]
**Acceptance criteria**:
- [x] Each function has found/not-found/empty tests
- [x] Parity tests against scalar for four scanners
- [ ] `find_attr_delimiter`, `scan_until_any` have no parity tests
**Dependencies**: none
**Files**: `crates/scrape-core/src/simd/scan.rs`
**Complexity**: low

### T-SIMD-002: Substring search
**Context**: `memmem` wrappers and `TextFinder`.
**Spec reference**: [[spec#FR-SIMD-007]], [[spec#FR-SIMD-008]], [[spec#FR-SIMD-009]], [[spec#FR-SIMD-010]]
**Acceptance criteria**:
- [x] Empty needle/haystack, overlap, multi-match cases tested
- [x] `TextFinder` methods tested
- [x] Parity tests for `find_text`, `contains_text`
**Dependencies**: none
**Files**: `crates/scrape-core/src/simd/text.rs`
**Complexity**: low

### T-SIMD-003: Class helpers
**Context**: scalar, allocation-free token matching and iteration.
**Spec reference**: [[spec#FR-SIMD-011]], [[spec#FR-SIMD-012]], [[spec#FR-SIMD-013]]
**Acceptance criteria**:
- [x] Whitespace variants (space, tab, LF, CR, mixed) tested
- [x] Parity with `split_ascii_whitespace`
- [x] Linear-time test with 1M tokens
**Dependencies**: none
**Files**: `crates/scrape-core/src/simd/whitespace.rs`
**Complexity**: low

### T-SIMD-004: Target label
**Context**: `simd_impl()` returns architecture/extension string.
**Spec reference**: [[spec#FR-SIMD-015]]
**Acceptance criteria**:
- [x] Returns non-empty static string (`test_simd_impl_returns_string`)
- [ ] Meaningful content assertions (see T-SIMD-008)
**Dependencies**: none
**Files**: `crates/scrape-core/src/simd/mod.rs`
**Complexity**: low

### T-SIMD-005: Feature gate and internal consumers
**Context**: `simd` gates the module and routes `has_class`/class filters to `contains_class`.
**Spec reference**: [[spec#FR-SIMD-014]], [[spec#FR-SIMD-016]]
**Acceptance criteria**:
- [x] `tag.rs` and `query/filter.rs` have `cfg` branches with the same semantics
- [x] Class token semantics tested via `tests/acceptance_274.rs`
**Dependencies**: T-SIMD-003
**Files**: `src/tag.rs`, `src/query/filter.rs`, `src/lib.rs`, `Cargo.toml`
**Complexity**: low

### T-SIMD-006: [gap] Make doc examples execute
**Context**: examples define `fn example()` but never call it, so assertions never run.
**Spec reference**: NFR-USE-SIMD-001
**Acceptance criteria**:
- [ ] Doc-tests invoke their assertions under `--features simd`
- [ ] `cargo test --doc --features simd` fails if an example is wrong
**Dependencies**: T-SIMD-001, T-SIMD-002, T-SIMD-003
**Files**: `src/simd/*.rs`
**Complexity**: low

### T-SIMD-007: [gap] Property-based parity tests
**Context**: parity corpora are small and fixed.
**Spec reference**: [[spec#FR-SIMD-017]]
**Acceptance criteria**:
- [ ] Randomized byte inputs compare all scanners and class helpers with scalar references
**Dependencies**: T-SIMD-001..003
**Files**: `src/simd/*.rs` tests
**Complexity**: medium

### T-SIMD-008: [gap] Decide fate of `simd_impl()`
**Context**: label does not describe actual vectorization (aarch64 always NEON).
**Spec reference**: [[spec#FR-SIMD-015]]
**Acceptance criteria**:
- [ ] Function renamed/removed/clarified with a CHANGELOG breaking-change entry if public API changes
**Dependencies**: T-SIMD-004
**Files**: `src/simd/mod.rs`
**Complexity**: low

### T-SIMD-009: [gap] Make `memchr` optional
**Context**: referenced only in `src/simd/`, yet always compiled.
**Spec reference**: [[spec#FR-SIMD-016]]
**Acceptance criteria**:
- [ ] `memchr = { optional = true }`, `simd = ["dep:memchr"]`; default build compiles
**Dependencies**: T-SIMD-005
**Files**: `crates/scrape-core/Cargo.toml`
**Complexity**: low

### T-SIMD-010: [gap] Correct stale SIMD documentation
**Context**: CLAUDE.md, `.claude/rules/continuous-improvement.md`, module docs ("parser and selector engine do not call these helpers") and `benches/simd.rs` labels disagree with the code.
**Spec reference**: [[spec#9. Open Questions]]
**Acceptance criteria**:
- [ ] Module doc mentions the `has_class`/filter use of `contains_class`
- [ ] Project docs no longer describe per-architecture SIMD dispatch
- [ ] Bench IDs renamed to reflect `memchr` vs naive
**Dependencies**: none
**Files**: `src/simd/mod.rs`, `CLAUDE.md`, `.claude/rules/continuous-improvement.md`, `benches/simd.rs`
**Complexity**: low
