---
tags: [sdd, tasks, bindings-python]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[parity-matrix]]", "[[../product/SRS]]"]
---

# Tasks: Python bindings

## Progress

- Implemented and verified: T-PY-001 to T-PY-012 (reverse-engineered, all `[x]`).
- Open gaps and follow-ups: T-PY-013 to T-PY-020.

```mermaid
flowchart TD
    T1[T-PY-001 module + packaging] --> T2[T-PY-002 config]
    T2 --> T3[T-PY-003 soup parse]
    T3 --> T4[T-PY-004 queries + errors]
    T4 --> T5[T-PY-005 compiled + extraction]
    T3 --> T6[T-PY-006 tag content]
    T6 --> T7[T-PY-007 navigation]
    T6 --> T8[T-PY-008 python protocol]
    T8 --> T9[T-PY-009 thread-safe iterator]
    T3 --> T10[T-PY-010 parse_batch]
    T1 --> T11[T-PY-011 stubs]
    T4 --> T12[T-PY-012 shared cases]
    T10 --> T13[T-PY-013 batch config]
    T8 --> T14[T-PY-014 __bool__]
    T11 --> T15[T-PY-015 stub dunders]
```

### T-PY-001: Module layout, exports, packaging
**Context**: `scrape_rs` facade over `scrape_rs._core`, abi3/abi3t wheels.
**Spec reference**: [[spec#FR-PY-001]], [[spec#FR-PY-029]], [[spec#FR-PY-030]]
**Acceptance criteria**:
- [x] `__all__` equals stub exports (`test_stub_declares_every_export`)
- [x] `gil_used = false` declared and GIL stays disabled on 3.15t (`test_import_keeps_gil_disabled`)
- [x] pyproject targets Python >= 3.11 with maturin
**Dependencies**: none
**Files**: `crates/scrape-py/python/scrape_rs/__init__.py`, `crates/scrape-py/src/lib.rs`, `crates/scrape-py/pyproject.toml`, `crates/scrape-py/Cargo.toml`
**Complexity**: low

### T-PY-002: SoupConfig
**Spec reference**: [[spec#FR-PY-002]], [[spec#FR-PY-003]]
**Acceptance criteria**:
- [x] kwargs defaults, getters/setters, repr (`test_config_all_fields`, `test_config_repr`)
- [x] config flows to core (strict mode, max depth acceptance tests)
- [ ] `preserve_whitespace` and `include_comments` change parse output (no binding test; see T-PY-016)
**Dependencies**: T-PY-001
**Files**: `crates/scrape-py/src/config.rs`
**Complexity**: low

### T-PY-003: Soup construction paths
**Spec reference**: [[spec#FR-PY-004]], [[spec#FR-PY-005]], [[spec#FR-PY-006]], [[spec#FR-PY-007]]
**Acceptance criteria**:
- [x] constructor raises `ValueError` on strict/depth errors
- [x] blank input gives empty document
- [x] `from_file` happy path and missing file
- [x] `parse_fragment` with contexts and depth error
**Dependencies**: T-PY-002
**Files**: `crates/scrape-py/src/soup.rs`, `crates/scrape-py/tests/test_soup.py`, `test_acceptance_bindings.py`, `test_fragment_and_extraction.py`
**Complexity**: medium

### T-PY-004: Soup queries and error mapping
**Spec reference**: [[spec#FR-PY-008]], [[spec#FR-PY-009]], [[spec#FR-PY-013]]
**Acceptance criteria**:
- [x] find/find_all/select semantics
- [x] invalid selector raises `ValueError` mentioning "selector"
- [x] properties `root`, `title`, `text`, `to_html`, `len`, `repr`, `str`
**Dependencies**: T-PY-003
**Files**: `crates/scrape-py/src/soup.rs`, `crates/scrape-py/src/error.rs`
**Complexity**: low

### T-PY-005: Compiled selectors and extraction
**Spec reference**: [[spec#FR-PY-010]], [[spec#FR-PY-011]], [[spec#FR-PY-012]]
**Acceptance criteria**:
- [x] `compile_selector` valid/invalid, `source`, repr
- [x] `find_compiled`/`select_compiled` on Soup and Tag
- [x] `select_text`/`select_attr` incl. missing attribute and invalid selector
**Dependencies**: T-PY-004
**Files**: `crates/scrape-py/src/selector.rs`, `soup.rs`, `tag.rs`
**Complexity**: medium

### T-PY-006: Tag content, attributes, classes
**Spec reference**: [[spec#FR-PY-014]], [[spec#FR-PY-015]], [[spec#FR-PY-020]], [[spec#FR-PY-021]]
**Acceptance criteria**:
- [x] name/text/inner_html/outer_html
- [x] get/has_attr/attrs/has_class/classes
- [x] `text_nodes()` descendants in order; `children_by_name` ASCII-insensitive; `children_by_class`
**Dependencies**: T-PY-003
**Files**: `crates/scrape-py/src/tag.rs`, `crates/scrape-py/tests/test_tag.py`
**Complexity**: medium

### T-PY-007: Navigation
**Spec reference**: [[spec#FR-PY-016]], [[spec#FR-PY-017]], [[spec#FR-PY-018]], [[spec#FR-PY-019]]
**Acceptance criteria**:
- [x] parent/children/siblings/descendants
- [x] parents/ancestors/closest (excludes self)
- [x] next_siblings/prev_siblings/siblings skip text nodes
- [x] scoped find/find_all/select
**Dependencies**: T-PY-006
**Files**: `crates/scrape-py/src/tag.rs`, `crates/scrape-py/tests/test_navigation.py`
**Complexity**: medium

### T-PY-008: Python data-model protocol
**Spec reference**: [[spec#FR-PY-022]], [[spec#FR-PY-024]]
**Acceptance criteria**:
- [x] getitem/KeyError, contains, len, iter
- [x] eq, hash, repr, str
- [ ] equality against non-Tag and truthiness covered (T-PY-014, T-PY-017)
**Dependencies**: T-PY-006
**Files**: `crates/scrape-py/src/tag.rs`
**Complexity**: low

### T-PY-009: Thread-safe iterator
**Spec reference**: [[spec#FR-PY-023]]
**Acceptance criteria**:
- [x] 8 threads share one iterator and drain 20 000 children exactly once (`test_shared_tag_iterator_yields_each_child_once`)
**Dependencies**: T-PY-008
**Files**: `crates/scrape-py/src/tag.rs`, `crates/scrape-py/tests/test_free_threading.py`
**Complexity**: medium

### T-PY-010: parse_batch
**Spec reference**: [[spec#FR-PY-025]], [[spec#FR-PY-026]]
**Acceptance criteria**:
- [x] order preserved, independent soups, empty list, `n_threads`
- [x] first failing index named in `ValueError`
- [ ] `RuntimeError` pool-failure path tested (T-PY-018)
**Dependencies**: T-PY-003
**Files**: `crates/scrape-py/src/lib.rs`, `crates/scrape-py/tests/test_batch.py`
**Complexity**: medium

### T-PY-011: Type stubs
**Spec reference**: [[spec#FR-PY-027]]
**Acceptance criteria**:
- [x] every public non-underscore member stubbed (`test_stub_declares_every_public_member`)
- [x] `py.typed` shipped
- [ ] dunders and signatures checked (T-PY-015)
**Dependencies**: T-PY-001
**Files**: `crates/scrape-py/python/scrape_rs/__init__.pyi`, `crates/scrape-py/tests/test_stub_parity.py`
**Complexity**: low

### T-PY-012: Shared cross-binding cases
**Spec reference**: [[spec#FR-PY-028]]
**Acceptance criteria**:
- [x] all 36 shared cases run (`test_shared_case`)
**Dependencies**: T-PY-004
**Files**: `crates/scrape-py/tests/test_shared.py`, `tests/shared/test_cases.json`
**Complexity**: low

### T-PY-013 (gap): Add `config` to `parse_batch`
**Status**: resolved by #390.
**Context**: Node accepts `parseBatch(docs, config)`; Python hardcodes `SoupConfig::default()` ([[parity-matrix#8 Gaps summary]] G-01).
**Spec reference**: [[spec#FR-PY-026]]
**Acceptance criteria**:
- [x] optional `config` parameter added and stubbed
- [x] test: strict config raises with failing index
**Dependencies**: T-PY-010
**Files**: `crates/scrape-py/src/lib.rs`, `__init__.pyi`
**Complexity**: low

### T-PY-014 (gap): Define truthiness of Tag and Soup
**Status**: resolved by #415: `__bool__` returns True.
**Context**: leaf `Tag` is falsy because only `__len__` exists.
**Spec reference**: [[spec#FR-PY-022]]
**Acceptance criteria**:
- [x] decision recorded; `__bool__` returns True or documented
- [x] test for `bool(leaf_tag)`
**Dependencies**: T-PY-008
**Files**: `crates/scrape-py/src/tag.rs`, `soup.rs`
**Complexity**: low

### T-PY-015 (gap): Stub parity for dunders and signatures
**Spec reference**: [[spec#FR-PY-027]]
**Acceptance criteria**:
- [ ] `Soup.__str__`, `Tag.__str__` declared (or intentionally omitted and documented)
- [ ] parity test inspects dunder members
**Dependencies**: T-PY-011
**Files**: `crates/scrape-py/python/scrape_rs/__init__.pyi`, `tests/test_stub_parity.py`
**Complexity**: low

### T-PY-016 (gap): Test config flags end to end
**Spec reference**: [[spec#FR-PY-003]]
**Acceptance criteria**:
- [ ] test with `preserve_whitespace=True` shows whitespace text nodes
- [x] test with `include_comments=True` shows comment in `to_html()`
**Dependencies**: T-PY-002
**Files**: `crates/scrape-py/tests/test_soup.py`
**Complexity**: low

### T-PY-017 (gap): Equality with foreign objects
**Acceptance criteria**:
- [ ] `tag == "x"` is False without exception; tags from different soups differ
**Dependencies**: T-PY-008
**Files**: `crates/scrape-py/tests/test_tag.py`
**Complexity**: low

### T-PY-018 (gap): Error-path tests
**Spec reference**: [[spec#FR-PY-026]], [[spec#6 Edge Cases and Error Handling]]
**Acceptance criteria**:
- [ ] `parse_batch(n_threads=-1)` and non-str items raise expected types
- [ ] `from_file` with non-UTF-8 file raises `ValueError`
**Dependencies**: T-PY-010
**Files**: `crates/scrape-py/tests/test_batch.py`, `test_soup.py`
**Complexity**: low

### T-PY-019 (gap): Accept `os.PathLike` in `from_file`
**Spec reference**: [[spec#FR-PY-006]]
**Acceptance criteria**:
- [x] `Soup.from_file(Path(...))` works; stub uses `str | os.PathLike[str]`
**Dependencies**: T-PY-003
**Files**: `crates/scrape-py/src/soup.rs`, `__init__.pyi`
**Complexity**: low

### T-PY-020 (gap): Fix misnamed test and doc claims
**Acceptance criteria**:
- [ ] rename `test_children_by_name_case_sensitive`
- [x] docs no longer claim "Identical API" or "Stable" without qualification (#343)
**Dependencies**: none
**Files**: `crates/scrape-py/tests/test_fragment_and_extraction.py`, `book/src/README.md`
**Complexity**: low

## Change url-encoding-streaming-handlers (2026-12-29)

### T-PY-021: Streaming end tag and pass-through handlers (#458, #459)
**Spec reference**: [[spec#FR-PY-033]], [[spec#FR-PY-035]]
**Acceptance criteria**:
- [x] Both handlers work and their objects fail after the handler returns
- [x] Declarations carry the pass-through limits
**Files**: `crates/scrape-py/src/`, `python/scrape_rs/`

## Change resource-bounds (2026-12-29)

### T-PY-022: Parse limit options (#474)
**Spec reference**: [[spec#FR-PY-002]], [[spec#FR-PY-007]]
**Acceptance criteria**:
- [x] `SoupConfig` has six fields; passed limits raise `ValueError` (`test_parse_limits.py`)
**Files**: `src/config.rs`, `python/scrape_rs/__init__.pyi`
