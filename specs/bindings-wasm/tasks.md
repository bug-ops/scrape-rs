---
tags: [sdd, tasks, bindings-wasm]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[../bindings-python/parity-matrix]]", "[[../product/SRS]]"]
---

# Tasks: WebAssembly bindings

## Progress

- Implemented and verified: T-WASM-001 to T-WASM-010.
- Open gaps and follow-ups: T-WASM-011 to T-WASM-018.

```mermaid
flowchart TD
    T1[T-WASM-001 init + package] --> T2[T-WASM-002 config]
    T2 --> T3[T-WASM-003 Soup parse]
    T3 --> T4[T-WASM-004 queries]
    T4 --> T5[T-WASM-005 compiled + extraction]
    T3 --> T6[T-WASM-006 Tag content]
    T6 --> T7[T-WASM-007 navigation]
    T6 --> T8[T-WASM-008 text nodes + filters]
    T3 --> T9[T-WASM-009 parseBatch + version]
    T4 --> T10[T-WASM-010 shared cases + dts check]
    T2 --> T11[T-WASM-011 config reuse]
    T9 --> T12[T-WASM-012 batch error test]
    T1 --> T13[T-WASM-013 support claims]
```

### T-WASM-001: Initialization and package format
**Spec reference**: [[spec#FR-WASM-001]], [[spec#FR-WASM-022]], [[spec#FR-WASM-023]]
**Acceptance criteria**:
- [x] `#[wasm_bindgen(start)] init` with panic hook feature
- [x] ESM package with `import` export and `pkg/` files
- [x] wasm-opt flags and size script defined
- [ ] panic hook / package consumption tested (none found)
**Dependencies**: none
**Files**: `crates/scrape-wasm/src/lib.rs`, `Cargo.toml`, `package.json`, `scripts/analyze-size.sh`
**Complexity**: low

### T-WASM-002: SoupConfig
**Spec reference**: [[spec#FR-WASM-002]]
**Acceptance criteria**:
- [x] defaults and setters tested (`test_soup_config_default`, `test_soup_config_setters`)
**Dependencies**: T-WASM-001
**Files**: `crates/scrape-wasm/src/config.rs`
**Complexity**: low

### T-WASM-003: Soup parse paths
**Spec reference**: [[spec#FR-WASM-003]], [[spec#FR-WASM-004]], [[spec#FR-WASM-005]]
**Acceptance criteria**:
- [x] constructor errors on strict and depth (`acceptance.rs`)
- [x] blank input
- [x] fragment parsing contexts
**Dependencies**: T-WASM-002
**Files**: `crates/scrape-wasm/src/soup.rs`, `tests/acceptance.rs`, `tests/web.rs`
**Complexity**: medium

### T-WASM-004: Queries and Soup getters
**Spec reference**: [[spec#FR-WASM-006]], [[spec#FR-WASM-010]]
**Acceptance criteria**:
- [x] find/findAll/select, invalid selector is an error
- [x] `root`, `title`, `text`, `toHtml`, `length`
**Dependencies**: T-WASM-003
**Files**: `crates/scrape-wasm/src/soup.rs`
**Complexity**: low

### T-WASM-005: Compiled selectors and extraction
**Spec reference**: [[spec#FR-WASM-008]], [[spec#FR-WASM-009]]
**Acceptance criteria**:
- [x] compile valid/invalid, reuse, Soup and Tag variants
- [x] `selectText`/`selectAttr` incl. missing attribute and invalid selector
**Dependencies**: T-WASM-004
**Files**: `crates/scrape-wasm/src/selector.rs`, `soup.rs`, `tag.rs`
**Complexity**: medium

### T-WASM-006: Tag content, attributes, classes
**Spec reference**: [[spec#FR-WASM-011]], [[spec#FR-WASM-012]]
**Acceptance criteria**:
- [x] name/text/innerHTML/outerHTML
- [x] get/attr/hasAttr/hasClass/classes
- [x] `attrs` object contents asserted (T-WASM-014)
**Dependencies**: T-WASM-003
**Files**: `crates/scrape-wasm/src/tag.rs`
**Complexity**: low

### T-WASM-007: Navigation
**Spec reference**: [[spec#FR-WASM-013]], [[spec#FR-WASM-014]], [[spec#FR-WASM-015]], [[spec#FR-WASM-016]]
**Acceptance criteria**:
- [x] parent, children, siblings, descendants
- [x] parents, ancestors, closest (excludes self)
- [x] next/prev siblings, siblings skip text nodes
- [x] scoped find, `length`
**Dependencies**: T-WASM-006
**Files**: `crates/scrape-wasm/src/tag.rs`, `tests/web.rs`
**Complexity**: medium

### T-WASM-008: textNodes and filters
**Spec reference**: [[spec#FR-WASM-017]]
**Acceptance criteria**:
- [x] `textNodes` descendants in order
- [x] `childrenByName` ASCII-insensitive (acceptance test)
- [x] `childrenByClass`
**Dependencies**: T-WASM-006
**Files**: `crates/scrape-wasm/src/tag.rs`
**Complexity**: low

### T-WASM-009: parseBatch and version
**Spec reference**: [[spec#FR-WASM-018]], [[spec#FR-WASM-019]]
**Acceptance criteria**:
- [x] ordered sequential batch, empty batch
- [x] `version()` tested
- [x] failing-index message tested (T-WASM-012)
**Dependencies**: T-WASM-003
**Files**: `crates/scrape-wasm/src/lib.rs`, `tests/web.rs`
**Complexity**: low

### T-WASM-010: Shared cases and declaration check
**Spec reference**: [[spec#FR-WASM-020]], [[spec#FR-WASM-021]]
**Acceptance criteria**:
- [x] 36 shared cases run in headless browsers
- [x] `check-dts.mjs` compares exported names; wired into CI
**Dependencies**: T-WASM-004
**Files**: `crates/scrape-wasm/tests/shared.rs`, `scripts/check-dts.mjs`, `js/index.d.ts`
**Complexity**: low

### T-WASM-011 (gap): Resolve SoupConfig move semantics
**Status**: resolved by #391.
**Context**: `Option<SoupConfig>` by value consumes the JS object.
**Acceptance criteria**:
- [x] test reusing one config for two `Soup` constructions
- [x] signature changed to a borrow, or the move documented in README and d.ts
**Dependencies**: T-WASM-002
**Files**: `crates/scrape-wasm/src/soup.rs`, `config.rs`, `tests/web.rs`
**Complexity**: medium

### T-WASM-012 (gap): Test `parseBatch` errors
**Status**: resolved by #390 and #410.
**Acceptance criteria**:
- [x] failing index named in the message
- [x] decide on optional `config` parameter (parity with Node, [[../bindings-python/parity-matrix]] G-01)
**Dependencies**: T-WASM-009
**Files**: `crates/scrape-wasm/src/lib.rs`, `tests/acceptance.rs`
**Complexity**: low

### T-WASM-013 (gap): Verify browser support and size claims
**Acceptance criteria**:
- [ ] one correct support table (README, `book/src/getting-started/installation.md`) consistent with bulk-memory and nontrapping-float-to-int
- [ ] one size figure produced by a tracked check; fix import path in installation doc (owner: tech-writer)
**Dependencies**: T-WASM-001
**Files**: `crates/scrape-wasm/README.md`, `book/src/getting-started/installation.md`
**Complexity**: low

### T-WASM-014 (gap): Assert `attrs` contents and error handling
**Acceptance criteria**:
- [x] test that `attrs` object holds every attribute
- [x] `Reflect::set` failure handled instead of ignored (the `attrs` getter now uses `Object::from_entries` and returns its error)
**Dependencies**: T-WASM-006
**Files**: `crates/scrape-wasm/src/tag.rs`, `tests/web.rs`
**Complexity**: low

### T-WASM-015 (gap): Compare types in check-dts
**Acceptance criteria**:
- [ ] `js/index.d.ts` either published or removed; `attrs`/`selectAttr` types agree with generated output
**Dependencies**: T-WASM-010
**Files**: `crates/scrape-wasm/scripts/check-dts.mjs`, `js/index.d.ts`
**Complexity**: medium

### T-WASM-016 (gap): Test fragment depth error and error text
**Acceptance criteria**:
- [ ] `parseFragment` with small `maxDepth` errors
- [x] selector error message text asserted; prefix decision aligned with Python/Node (G-05)
**Dependencies**: T-WASM-003
**Files**: `crates/scrape-wasm/tests/acceptance.rs`
**Complexity**: low

### T-WASM-017 (gap): Package consumption by CommonJS
**Acceptance criteria**:
- [ ] decide `require` support or document ESM-only; add a package smoke test
**Dependencies**: T-WASM-001
**Files**: `crates/scrape-wasm/package.json`
**Complexity**: medium

### T-WASM-018 (gap): Rename misleading test
**Acceptance criteria**:
- [ ] rename `test_children_by_name_case_normalized`
**Dependencies**: none
**Files**: `crates/scrape-wasm/tests/web.rs`
**Complexity**: low

## Change url-encoding-streaming-handlers (2026-12-29)

### T-WASM-019: Streaming end tag and pass-through handlers (#458, #459)
**Spec reference**: [[spec#FR-WASM-026]]
**Acceptance criteria**:
- [x] Both handlers work and their objects fail after the handler returns
- [x] Declarations carry the pass-through limits
**Files**: `crates/scrape-wasm/src/`, `js/index.d.ts`

## Change resource-bounds (2026-12-29)

### T-WASM-020: Parse limit options (#474)
**Spec reference**: [[spec#FR-WASM-002]], [[spec#FR-WASM-003]]
**Acceptance criteria**:
- [x] `maxAttributes` and `maxExtraNodes` have checked accessors and are applied (`parse_limits.test.mjs`)
**Files**: `src/config.rs`, `js/index.d.ts`
