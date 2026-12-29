---
tags: [sdd, tasks, bindings-node]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[../bindings-python/parity-matrix]]", "[[../product/SRS]]"]
---

# Tasks: Node.js bindings

## Progress

- Implemented and verified: T-NODE-001 to T-NODE-010.
- Open gaps and follow-ups: T-NODE-011 to T-NODE-017.

```mermaid
flowchart TD
    T1[T-NODE-001 package + loader] --> T2[T-NODE-002 config]
    T2 --> T3[T-NODE-003 Soup parse]
    T3 --> T4[T-NODE-004 queries + errors]
    T4 --> T5[T-NODE-005 compiled + extraction]
    T3 --> T6[T-NODE-006 Tag content]
    T6 --> T7[T-NODE-007 navigation]
    T6 --> T8[T-NODE-008 text nodes + filters]
    T3 --> T9[T-NODE-009 parseBatch]
    T4 --> T10[T-NODE-010 shared cases]
    T1 --> T11[T-NODE-011 Node 20 CI]
    T3 --> T12[T-NODE-012 config behaviour tests]
    T1 --> T13[T-NODE-013 README SoupOptions]
```

### T-NODE-001: Package, loader, platform packages
**Spec reference**: [[spec#FR-NODE-001]], [[spec#FR-NODE-002]], [[spec#FR-NODE-022]]
**Acceptance criteria**:
- [x] main package ships `index.js` and `index.d.ts`
- [x] six platform packages with `os`/`cpu`/`libc` constraints
- [x] `verify-package.sh` installs tarballs offline and loads them
- [x] CI diff check for generated files
**Dependencies**: none
**Files**: `crates/scrape-node/package.json`, `index.js`, `index.d.ts`, `npm/*/package.json`, `scripts/verify-package.sh`
**Complexity**: medium

### T-NODE-002: SoupConfig
**Spec reference**: [[spec#FR-NODE-003]]
**Acceptance criteria**:
- [x] optional fields with defaults 512/false/false/false
- [x] config reaches core (strict mode and maxDepth acceptance tests)
- [ ] flag effects verified (T-NODE-012)
**Dependencies**: T-NODE-001
**Files**: `crates/scrape-node/src/config.rs`
**Complexity**: low

### T-NODE-003: Soup parse paths
**Spec reference**: [[spec#FR-NODE-004]], [[spec#FR-NODE-005]], [[spec#FR-NODE-006]], [[spec#FR-NODE-007]]
**Acceptance criteria**:
- [x] constructor throws on strict and depth errors
- [x] blank input accepted
- [x] `fromFile` success and missing file
- [x] `parseFragment` contexts
**Dependencies**: T-NODE-002
**Files**: `crates/scrape-node/src/soup.rs`, `tests/soup.test.js`, `tests/acceptance.test.js`, `tests/fragment_and_extraction.test.js`
**Complexity**: medium

### T-NODE-004: Queries and error mapping
**Spec reference**: [[spec#FR-NODE-008]], [[spec#FR-NODE-009]], [[spec#FR-NODE-012]]
**Acceptance criteria**:
- [x] find/findAll/select, selector syntax coverage
- [x] invalid selector throws
- [x] getters `root`, `title`, `text`, `length`, `toHtml`
**Dependencies**: T-NODE-003
**Files**: `crates/scrape-node/src/soup.rs`, `src/error.rs`, `tests/selectors.test.js`
**Complexity**: low

### T-NODE-005: Compiled selectors and extraction
**Spec reference**: [[spec#FR-NODE-010]], [[spec#FR-NODE-011]]
**Acceptance criteria**:
- [x] compile, reuse, invalid
- [x] `selectText` / `selectAttr` on Soup and Tag with `null` for missing
**Dependencies**: T-NODE-004
**Files**: `crates/scrape-node/src/selector.rs`, `soup.rs`, `tag.rs`
**Complexity**: medium

### T-NODE-006: Tag content, attributes, classes
**Spec reference**: [[spec#FR-NODE-013]], [[spec#FR-NODE-014]]
**Acceptance criteria**:
- [x] `name`, `text`, `innerHTML`, `outerHTML`
- [x] `get`, `attr`, `hasAttr`, `attrs`, `hasClass`, `classes`
**Dependencies**: T-NODE-003
**Files**: `crates/scrape-node/src/tag.rs`, `tests/tag.test.js`
**Complexity**: low

### T-NODE-007: Navigation
**Spec reference**: [[spec#FR-NODE-015]], [[spec#FR-NODE-016]], [[spec#FR-NODE-017]], [[spec#FR-NODE-018]]
**Acceptance criteria**:
- [x] parent, children, siblings, descendants
- [x] parents, ancestors, closest, nextSiblings, prevSiblings, siblings
- [x] scoped find, `length`
**Dependencies**: T-NODE-006
**Files**: `crates/scrape-node/src/tag.rs`, `tests/navigation.test.js`
**Complexity**: medium

### T-NODE-008: textNodes and filters
**Spec reference**: [[spec#FR-NODE-019]]
**Acceptance criteria**:
- [x] `textNodes` returns descendants in order
- [x] `childrenByName` ignores ASCII case (acceptance test)
- [x] `childrenByClass`
**Dependencies**: T-NODE-006
**Files**: `crates/scrape-node/src/tag.rs`
**Complexity**: low

### T-NODE-009: parseBatch and version
**Spec reference**: [[spec#FR-NODE-020]], [[spec#FR-NODE-021]]
**Acceptance criteria**:
- [x] order, empty, config, large batch, malformed doc
- [x] first failing index named
- [x] `version()` returns string
**Dependencies**: T-NODE-003
**Files**: `crates/scrape-node/src/batch.rs`, `src/lib.rs`, `tests/batch.test.js`
**Complexity**: low

### T-NODE-010: Shared cases and runner
**Spec reference**: [[spec#FR-NODE-023]], [[spec#FR-NODE-024]]
**Acceptance criteria**:
- [x] all 36 shared cases executed
- [x] runner fails on zero tests
**Dependencies**: T-NODE-004
**Files**: `crates/scrape-node/tests/shared.test.js`, `scripts/run-tests.mjs`
**Complexity**: low

### T-NODE-011 (gap): Test or drop Node 20
**Context**: resolved by #354: `engines.node >= 22`; CI matrix 22/24/26.
**Acceptance criteria**:
- [x] Node 20 added to CI matrix, or `engines` and docs raised to 22
**Dependencies**: T-NODE-001
**Files**: `.github/workflows/ci.yml`, `crates/scrape-node/package.json`
**Complexity**: low

### T-NODE-012 (gap): Config behaviour tests
**Spec reference**: [[spec#FR-NODE-003]]
**Acceptance criteria**:
- [ ] `preserveWhitespace: true` keeps whitespace text nodes
- [ ] `includeComments: true` keeps comments in `toHtml()`
- [ ] out-of-range `maxDepth` behaviour documented and tested
**Dependencies**: T-NODE-002
**Files**: `crates/scrape-node/tests/soup.test.js`
**Complexity**: low

### T-NODE-013 (gap): Fix README `SoupOptions`
**Context**: README imports a non-existent `SoupOptions` type (owner: tech-writer).
**Acceptance criteria**:
- [x] README uses `SoupConfig`
**Dependencies**: none
**Files**: `crates/scrape-node/README.md`
**Complexity**: low

### T-NODE-014 (gap): Document or fix wrapper identity
**Acceptance criteria**:
- [ ] README states tags are compared by value (`outerHTML`) or an `equals` method is added
**Dependencies**: none
**Files**: `crates/scrape-node/src/tag.rs`, `README.md`
**Complexity**: low

### T-NODE-015 (gap): Rename misleading tests
**Acceptance criteria**:
- [ ] rename "should be case sensitive for tag names" and "should skip elements without attribute"
**Dependencies**: none
**Files**: `crates/scrape-node/tests/fragment_and_extraction.test.js`
**Complexity**: low

### T-NODE-016 (gap): Nullable typing of `selectAttr`
**Acceptance criteria**:
- [ ] declared type matches runtime (`string | null`)
**Dependencies**: T-NODE-005
**Files**: `crates/scrape-node/src/soup.rs`, `tag.rs`, `index.d.ts`
**Complexity**: low

### T-NODE-017 (gap): Error-path tests
**Acceptance criteria**:
- [ ] non-string batch items, negative `maxDepth`, invalid UTF-8 file produce documented errors
**Dependencies**: T-NODE-003
**Files**: `crates/scrape-node/tests/acceptance.test.js`
**Complexity**: low

## Change url-encoding-streaming-handlers (2026-12-29)

### T-NODE-018: Streaming end tag and pass-through handlers (#458, #459)
**Spec reference**: [[spec#FR-NODE-027]]
**Acceptance criteria**:
- [x] Both handlers work and their objects fail after the handler returns
- [x] Declarations carry the pass-through limits
**Files**: `crates/scrape-node/src/`, `index.d.ts`, `index.js`

## Change resource-bounds (2026-12-29)

### T-NODE-019: Parse limit options (#474)
**Spec reference**: [[spec#FR-NODE-003]], [[spec#FR-NODE-004]]
**Acceptance criteria**:
- [x] `maxAttributes` and `maxExtraNodes` are range checked and applied, also in batches (`parse_limits.test.js`)
**Files**: `src/config.rs`, `index.d.ts`
