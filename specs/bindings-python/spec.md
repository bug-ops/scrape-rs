---
tags: [sdd, spec, bindings-python]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[parity-matrix]]", "[[../bindings-node/spec]]", "[[../bindings-wasm/spec]]", "[[../product/SRS]]"]
---

# Specification: Python bindings (`fast-scrape` / `scrape_rs`)

Reverse-engineered from `crates/scrape-py` at workspace version 0.3.0 (pre-1.0, PyO3 0.30). Cross-binding comparison: [[parity-matrix]].

## 1. Overview

### Problem
Python users need BeautifulSoup-like HTML parsing and CSS selection at native speed, with a typed API that works on standard and free-threaded CPython.

### Goal
Expose `scrape-core` (`Soup`, `Tag`, `CompiledSelector`, `SoupConfig`, batch parsing) as the PyPI package `fast-scrape`, import name `scrape_rs`, built as a PyO3 extension module `scrape_rs._core` re-exported by `python/scrape_rs/__init__.py`.

### Out of Scope
- Mutation of a parsed document and DOM serialization options beyond `to_html()` (not exposed; core only).
- Async API, pickling, lxml/BeautifulSoup compatibility shims.
- Parse warnings (removed from core in #333).

## 2. User Stories

### US-PY-001: Parse and query
AS A Python developer I WANT `Soup(html).find("div.item")` SO THAT I extract data with CSS selectors.
- GIVEN valid HTML WHEN I call `Soup(html)` and `find("a[href]")` THEN I receive a `Tag` or `None`.

### US-PY-002: Reuse compiled selectors
AS A scraper author I WANT `compile_selector` SO THAT repeated queries skip selector parsing.
- GIVEN a `CompiledSelector` WHEN I call `soup.select_compiled(sel)` on several documents THEN each returns the matching tags.

### US-PY-003: Batch parse in parallel
AS A data engineer I WANT `parse_batch(docs, n_threads)` SO THAT many documents are parsed on all cores without blocking other Python threads.
- GIVEN 100 documents WHEN I call `parse_batch` THEN I receive 100 `Soup` objects in input order.

### US-PY-004: Fail loudly on bad input
AS A developer I WANT parse and selector failures as `ValueError` SO THAT I can handle them with a single exception type.
- GIVEN strict mode and a stray end tag WHEN I construct `Soup` THEN `ValueError` is raised.

### US-PY-005: Typed, free-threaded use
AS A library user I WANT type stubs and a GIL-free module SO THAT IDEs type-check my code and threads scale on CPython 3.15t.
- GIVEN `abi3t` wheel on 3.15t WHEN I import `scrape_rs` THEN the GIL stays disabled.

## 3. Functional Requirements

### FR-PY-001: Module layout and exports
WHEN `scrape_rs` is imported THE SYSTEM SHALL re-export `CompiledSelector`, `Soup`, `SoupConfig`, `Tag`, `compile_selector`, `parse_batch` and `__version__` from `scrape_rs._core`, list exactly these in `__all__`, and set `__version__` to the crate version (`CARGO_PKG_VERSION`).
**Priority**: must
**Source**: `crates/scrape-py/python/scrape_rs/__init__.py`, `crates/scrape-py/src/lib.rs` (`core_module`)
**Verified by**: `crates/scrape-py/tests/test_stub_parity.py::test_stub_declares_every_export`

### FR-PY-002: SoupConfig construction and mutation
WHEN `SoupConfig(max_depth=512, strict_mode=False, preserve_whitespace=False, include_comments=False, max_attributes=1024, max_extra_nodes=100000)` is called THE SYSTEM SHALL create a mutable object whose six fields are readable and writable properties and whose `__repr__` is `SoupConfig(max_depth=.., strict_mode=.., preserve_whitespace=.., include_comments=.., max_attributes=.., max_extra_nodes=..)`.
**Priority**: must
**Source**: `crates/scrape-py/src/config.rs` (`PySoupConfig`)
**Verified by**: `test_soup.py::TestSoupParsing::test_config_all_fields`, `::test_config_repr`

### FR-PY-003: Config passthrough to core
WHEN a config is supplied THE SYSTEM SHALL convert it with `to_core()` into `scrape_core::SoupConfig::builder()` and, when absent, use the default (`max_depth=512`, all flags false).
**Priority**: must
**Source**: `config.rs` (`to_core`, `Default`), `soup.rs` (`Soup::new`)
**Verified by**: `test_acceptance_bindings.py::test_soup_strict_mode_malformed_raises_value_error`, `::test_soup_max_depth_exceeded_raises_value_error`. `preserve_whitespace`/`include_comments` effect on parsed output: none found (see [[#9 Open Questions]])

### FR-PY-004: Soup constructor
WHEN `Soup(html, config=None)` is called THE SYSTEM SHALL parse via `Soup::parse_with_config` and raise `ValueError` carrying the core error text if parsing fails (strict mode violation, `max_depth` overflow).
**Priority**: must
**Source**: `soup.rs` (`PySoup::new`), `error.rs` (`impl IntoPyErr for ParseError`)
**Verified by**: `test_acceptance_bindings.py` (strict mode, max depth), `test_soup.py::TestSoupParsing::test_parse_simple`

### FR-PY-005: Blank input yields an empty document
WHEN the input is empty or only HTML whitespace THE SYSTEM SHALL return an empty `Soup` without error, including in strict mode.
**Priority**: must
**Source**: core `Soup::parse_with_config` (`is_html_whitespace`), `soup.rs`
**Verified by**: `test_acceptance_bindings.py::test_soup_blank_input_is_accepted`, `test_soup.py::test_parse_empty_returns_empty_soup`

### FR-PY-006: Parse from file
WHEN `Soup.from_file(path, config=None)` is called with `str` or `os.PathLike[str]` THE SYSTEM SHALL read the file as UTF-8 text and parse it, raising `ValueError("Failed to read file: <io error>")` if reading fails.
**Priority**: must
**Source**: `soup.rs` (`from_file`)
**Verified by**: `test_soup.py::TestSoupFromFile` (`test_from_file`, `test_from_file_with_config`, `test_from_file_not_found_raises`), `crates/scrape-py/tests/test_accept_447.py`

### FR-PY-007: Fragment parsing
WHEN `Soup.parse_fragment(html, context=None, config=None)` is called THE SYSTEM SHALL parse without html/body wrapping using `context` (default `"body"`) and raise `ValueError` on parse errors, including a passed limit (depth, attributes, nodes).
**Priority**: must
**Source**: `soup.rs` (`parse_fragment`)
**Verified by**: `test_fragment_and_extraction.py::TestFragmentParsing` (10 tests), `test_acceptance_bindings.py::test_parse_fragment_max_depth_exceeded_raises_value_error`

### FR-PY-008: Document queries
WHEN `find`, `find_all` or `select` is called on `Soup` THE SYSTEM SHALL return `Tag | None` or `list[Tag]` in document order; `select` is an alias of `find_all`.
**Priority**: must
**Source**: `soup.rs` (`find`, `find_all`, `select`)
**Verified by**: `test_soup.py::TestSoupFind`

### FR-PY-009: Invalid selector error
WHEN any selector-taking method receives invalid CSS THE SYSTEM SHALL raise `ValueError` with the core error text (`invalid selector at line L, column C: <reason>`).
**Priority**: must
**Source**: `error.rs` (`impl IntoPyErr for QueryError`)
**Verified by**: `test_soup.py::TestSoupErrors::test_invalid_selector_raises_value_error`, `test_navigation.py::TestScopedQueries::test_find_within_invalid_selector_raises`, `TestClosest::test_closest_raises_on_invalid_selector`, `test_fragment_and_extraction.py::TestCompiledSelector::test_compile_invalid_selector_raises`

### FR-PY-010: Compiled selectors
WHEN `compile_selector(s)` is called THE SYSTEM SHALL return a `CompiledSelector` exposing `source` (read-only) and `__repr__` `CompiledSelector('<source>')`, raising `ValueError` on invalid syntax; `CompiledSelector` has no Python constructor.
**Priority**: must
**Source**: `lib.rs` (`compile_selector`), `selector.rs`
**Verified by**: `test_fragment_and_extraction.py::TestCompiledSelector` (`test_compile_simple_selector`, `test_compiled_selector_repr`, `test_compile_invalid_selector_raises`)

### FR-PY-011: Compiled selector matching
WHEN `find_compiled` / `select_compiled` is called on `Soup` or `Tag` THE SYSTEM SHALL return the first match (`Tag | None`) or all matches (`list[Tag]`) without re-parsing the selector; `Tag` variants search descendants only.
**Priority**: must
**Source**: `soup.rs`, `tag.rs`
**Verified by**: `test_fragment_and_extraction.py::TestCompiledSelector`, `::TestScopedExtractionMethods::test_tag_find_compiled`, `::test_tag_select_compiled`

### FR-PY-012: Bulk extraction
WHEN `select_text(selector)` or `select_attr(selector, attr)` is called on `Soup` or `Tag` THE SYSTEM SHALL return `list[str]` of element text or `list[str | None]` of attribute values (None for a missing attribute), one entry per matching element.
**Priority**: must
**Source**: `soup.rs`, `tag.rs`
**Verified by**: `test_fragment_and_extraction.py::TestExtractionMethods`, `::TestScopedExtractionMethods`

### FR-PY-013: Soup properties and serialization
WHEN `root`, `title`, `text` are read THE SYSTEM SHALL return `Tag | None`, `str | None`, `str` (all text, tags stripped); `to_html()` and `str(soup)` SHALL return the serialized document; `len(soup)` SHALL return the node count; `repr(soup)` SHALL be `Soup(nodes=N)`.
**Priority**: must
**Source**: `soup.rs`
**Verified by**: `test_soup.py::TestSoupProperties` (title, title_missing, text, root, to_html, len, repr, str)

### FR-PY-014: Tag content properties
WHEN `name`, `text`, `inner_html`, `outer_html` are read THE SYSTEM SHALL return the tag name (`str | None`), descendant text, and serialized inner/outer HTML.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `test_tag.py::TestTagContent`

### FR-PY-015: Tag attributes and classes
WHEN `get(name)`, `has_attr(name)`, `attrs`, `has_class(c)`, `classes` are used THE SYSTEM SHALL return the attribute value or `None`, a bool, a fresh `dict[str, str]`, a bool, and a list of class tokens split on ASCII whitespace. `attrs` iteration order is that of the core `HashMap` and is unspecified.
**Priority**: must
**Source**: `tag.rs` (`attrs` iterates `node.kind().attributes()`)
**Verified by**: `test_tag.py::TestTagAttributes`; class token whitespace rules via `tests/shared/test_cases.json` cases `class_non_breaking_space_is_part_of_the_token`, `class_form_feed_separates_tokens` run by `test_shared.py`

### FR-PY-016: Basic navigation properties
WHEN `parent`, `children`, `next_sibling`, `prev_sibling`, `descendants` are read THE SYSTEM SHALL return element tags only (text and comment nodes are skipped), `None` where no element exists, and an empty list for leaves.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `test_navigation.py::TestParentNavigation`, `TestChildNavigation`, `TestSiblingNavigation`, `TestDescendants`

### FR-PY-017: Ancestors and closest
WHEN `parents` / `ancestors` are read THE SYSTEM SHALL return all ancestor elements nearest first (`ancestors` is an alias); WHEN `closest(selector)` is called THE SYSTEM SHALL return the nearest ancestor matching the selector, excluding the tag itself, or `None`.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `test_navigation.py::TestParentsAndAncestors`, `::TestClosest` (including `test_closest_excludes_self`)

### FR-PY-018: Sibling collections
WHEN `next_siblings`, `prev_siblings`, `siblings` are read THE SYSTEM SHALL return following siblings in document order, preceding siblings in reverse order, and all siblings except self in document order, skipping non-element nodes.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `test_navigation.py::TestNextSiblings`, `TestPrevSiblings`, `TestSiblings`

### FR-PY-019: Scoped queries
WHEN `find`, `find_all`, `select` are called on a `Tag` THE SYSTEM SHALL search descendants only; the tag itself is never returned.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `test_navigation.py::TestScopedQueries`

### FR-PY-020: text_nodes
WHEN `tag.text_nodes()` is called (a method, not a property) THE SYSTEM SHALL return the text of all descendant text nodes in document order.
**Priority**: must
**Source**: `tag.rs` (`text_nodes`)
**Verified by**: `test_acceptance_bindings.py::test_text_nodes_returns_descendants_in_document_order`, `test_fragment_and_extraction.py::TestTextNodes`

### FR-PY-021: Filtered children
WHEN `children_by_name(name)` is called THE SYSTEM SHALL return direct child elements whose tag name equals `name` ignoring ASCII case; WHEN `children_by_class(c)` is called THE SYSTEM SHALL return direct children having class `c`.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `test_acceptance_bindings.py::test_children_by_name_ignores_ascii_case`, `test_fragment_and_extraction.py::TestFilteredIterators`

### FR-PY-022: Python data-model protocol on Tag
WHEN a `Tag` is used with Python operators THE SYSTEM SHALL support `tag[name]` (`KeyError("Attribute '<name>' not found")` if absent), `name in tag` (attribute test), `len(tag)` (child element count), `iter(tag)` (child elements), `==` (same document instance and same node), `hash(tag)` consistent with equality, `repr(tag)` = `Tag('<name>')` (`?` if unnamed) and `str(tag)` = outer HTML.
**Priority**: must
**Source**: `tag.rs` (`__getitem__`, `__contains__`, `__len__`, `__iter__`, `__eq__`, `__hash__`, `__repr__`, `__str__`)
**Verified by**: `test_tag.py::TestTagPythonProtocol` (getitem, getitem_missing_raises_key_error, contains, len, iter, repr, str, eq, eq_different_elements, hash, hash_same_element_same_hash). Not verified: equality with a non-`Tag` object, truthiness.

### FR-PY-023: Thread-safe child iterator
WHEN a single `Tag` iterator is shared across threads THE SYSTEM SHALL yield each child exactly once (frozen pyclass, atomic cursor advanced with `try_update`) and never raise a borrow error.
**Priority**: must
**Source**: `tag.rs` (`PyTagIterator`)
**Verified by**: `crates/scrape-py/tests/test_free_threading.py::test_shared_tag_iterator_yields_each_child_once`

### FR-PY-024: Tags keep their document alive
WHEN a `Tag` outlives its `Soup` variable THE SYSTEM SHALL keep the document valid because each `Tag` holds an `Arc<Soup>`.
**Priority**: must
**Source**: `tag.rs` (`PyTag { soup: Arc<Soup>, id }`)
**Verified by**: indirectly by every test using `soup.find(...).text` on a temporary; no dedicated test

### FR-PY-025: parse_batch
WHEN `parse_batch(documents: list[str], n_threads=None)` is called THE SYSTEM SHALL parse all documents in parallel with the GIL released, return `list[Soup]` in input order, and use the global rayon pool when `n_threads` is `None` or a private pool of that size otherwise; an empty list returns an empty list.
**Priority**: must
**Source**: `lib.rs` (`parse_batch`, `py.detach`, `ThreadPoolBuilder`)
**Verified by**: `test_batch.py::TestParseBatch` (simple, preserves_order, with_threads, empty_list, single_document, large_documents, returns_soup_instances, soups_are_independent)

### FR-PY-026: parse_batch errors
WHEN any document fails to parse THE SYSTEM SHALL raise `ValueError("document <index>: <cause>")` for the first failing index in input order; WHEN the thread pool cannot be built THE SYSTEM SHALL raise `RuntimeError`. `parse_batch(documents, n_threads=None, config=None)` SHALL apply `config` to every document and use the default without it.
**Priority**: must
**Source**: `lib.rs` (`parse_batch` collect)
**Verified by**: `test_acceptance_bindings.py::test_parse_batch_error_names_first_failing_index`. RuntimeError path: none found.

### FR-PY-027: Type stubs
WHEN a type checker analyses `scrape_rs` THE SYSTEM SHALL provide `__init__.pyi` and `py.typed` declaring every public (non-underscore) member of `CompiledSelector`, `Soup`, `SoupConfig`, `Tag` and every name in `__all__`.
**Priority**: must
**Source**: `python/scrape_rs/__init__.pyi`, `python/scrape_rs/py.typed`
**Verified by**: `test_stub_parity.py::test_stub_declares_every_export`, `::test_stub_declares_every_public_member` (checks public names only; dunders and signatures are not checked)

### FR-PY-028: Shared cross-binding cases
WHEN the Python tests run THE SYSTEM SHALL execute every case in `tests/shared/test_cases.json` against `Soup` and assert the documented expectations.
**Priority**: should
**Source**: `crates/scrape-py/tests/test_shared.py`, `tests/shared/test_cases.json`
**Verified by**: `test_shared.py::test_shared_case` (36 parametrized cases), `TestSharedVersion::test_json_version`

### FR-PY-029: Free-threaded module declaration
WHEN the extension is loaded on a free-threaded interpreter THE SYSTEM SHALL declare `gil_used = false` and leave the GIL disabled.
**Priority**: must
**Source**: `lib.rs` (`#[pymodule(gil_used = false)]`)
**Verified by**: `test_free_threading.py::test_import_keeps_gil_disabled` (runs only on a `Py_GIL_DISABLED` build; CI matrix includes `3.15t`)

### FR-PY-030: Packaging
WHEN the package is built THE SYSTEM SHALL use maturin (`module-name = "scrape_rs._core"`, `python-source = "python"`), target Python >= 3.11 with `abi3-py311` and `abi3t-py315`, and link `scrape-core` with features `parallel`, `streaming` and `encoding`.
**Priority**: must
**Source**: `crates/scrape-py/pyproject.toml`, `crates/scrape-py/Cargo.toml`
**Verified by**: CI job `Python` (`.github/workflows/ci.yml`, matrix 3.11-3.15 and 3.15t); no local test

### FR-PY-031: Text options
WHEN `Soup.get_text(separator="", strip=False)` or `Tag.get_text` is called THE SYSTEM SHALL return what core `text_with` returns.
**Priority**: must
**Source**: `crates/scrape-py/src/`
**Verified by**: `crates/scrape-py/tests/test_accept_365.py`, `tests/shared/io_cases.json`

### FR-PY-032: Byte input
WHEN `Soup.from_bytes(data, encoding=None, *, fallback=None, config=None)` is called THE SYSTEM SHALL decode and parse as core `parse_bytes`; `Soup.encoding` SHALL be a report with `name`, `source`, `had_replacements`, or `None` for `str` input.
**Priority**: must
**Source**: `crates/scrape-py/src/encoding.rs`
**Verified by**: `crates/scrape-py/tests/test_accept_364.py`, `tests/shared/io_cases.json`

### FR-PY-033: Streaming rewriter
WHEN a `StreamingSoup` is used THE SYSTEM SHALL register `on_element`, `on_text` and `on_end_tag` handlers before the first `write`, return rewritten bytes from `write` and `end`, and escape inserted content unless `html=True`. A handler exception SHALL propagate unchanged and end the stream; an awaitable returned by a handler raises `TypeError`; late registration, a re-entrant call, and use after `end` or a failure raise with the `StreamSlot` messages (FR-STRM-029), and a `StreamingElement` used after its callback raises; `on_end_tag` passes a `StreamingEndTag` (`tag_name()`, `before(content, html=False)`, `after(content, html=False)`) that raises `RuntimeError` after its handler returned; a selector the stream rejects (FR-STRM-007, FR-STRM-033) raises `ValueError`.
**Priority**: must
**Source**: `crates/scrape-py/src/streaming.rs`
**Verified by**: `crates/scrape-py/tests/test_streaming.py`, `test_accept_447.py`, `test_accept_458.py`, `test_accept_458_holdout.py`

### FR-PY-034: XML and byte input
THE SYSTEM SHALL provide `Soup.parse_xml(xml, config=None)`, `Soup.parse_fragment_bytes(data, encoding=None, *, context=None, fallback=None, config=None)` and `parse_batch_bytes(documents, encoding=None, *, fallback=None, n_threads=None, config=None)` with the core behaviour, raising `ValueError` on parse failure.
**Priority**: must
**Source**: `crates/scrape-py/src/`
**Verified by**: `crates/scrape-py/tests/test_accept_447.py`

### FR-PY-035: Streaming options and document handlers
THE SYSTEM SHALL accept `StreamingSoup(max_memory=67108864, encoding=None, pass_through_on_memory_limit=False)`, expose the property `passed_through` (updated after every write; inside a handler, the value from before the current call) and `on_doctype`, `on_comment`, `on_document_end` with `StreamingDoctype` (`name()`, `public_id()`, `system_id()`), `StreamingComment` (`text()`, `remove()`, `replace(content, html=False)`) and `StreamingDocumentEnd` (`append(content, html=False)`), and `on_pass_through` with `StreamingPassThrough` (`append(content, html=False)`), with the limits of FR-STRM-035 in the stubs. A comment, document-end or pass-through object used after its handler returned raises; a doctype object stays readable.
**Priority**: must
**Source**: `crates/scrape-py/src/`
**Verified by**: `crates/scrape-py/tests/test_accept_447.py`, `test_accept_458.py`

## 4. Non-Functional Requirements

### NFR-PERF-PY-001: GIL released during batch parsing
`parse_batch` SHALL run parsing inside `py.detach` so other Python threads progress. Source `lib.rs`. Verified: none (not measured).

### NFR-PERF-PY-002: Pool cost
Each `parse_batch` call with `n_threads` SHALL build its own rayon pool (documented in the docstring); callers wanting reuse pass `None`.

### NFR-REL-PY-001: Free-threading safety
All exposed classes SHALL be `Send + Sync`; `SoupConfig` mutation relies on PyO3 atomic borrow checking; the tag iterator is frozen. Verified by `test_free_threading.py`.

### NFR-COM-PY-001: Stable ABI
Wheels SHALL use `abi3` (3.11+) and `abi3t` for free-threaded 3.15+; no wheels for 3.13t/3.14t (README). Source `Cargo.toml`, `README.md`.

### NFR-POR-PY-001: Platforms
CI SHALL test Ubuntu (3.11, 3.12, 3.13, 3.14, 3.15, 3.15t), macOS and Windows (3.12). Source `.github/workflows/ci.yml` job `build-python`.

### NFR-USE-PY-001: Typed package
The package SHALL ship `py.typed` and stubs (FR-PY-027); `Typing :: Typed` classifier set.

### NFR-SEC-PY-001: No unsafe, bounded depth
The crate SHALL compile under workspace `unsafe_code = "deny"`; deep nesting is rejected by `max_depth` (default 512) rather than overflowing the stack (#321).

### NFR-MNT-PY-001: Lint and format
Python sources SHALL pass `ruff` (rules E, W, F, I, B, C4, UP, ARG, SIM; line length 100; target py311) via `mise run py:lint`.

## 5. Data Model

| Python type | Rust | Fields | Notes |
|---|---|---|---|
| `Soup` | `PySoup { inner: Arc<scrape_core::Soup> }` | arena document | immutable after parse |
| `Tag` | `PyTag { soup: Arc<Soup>, id: NodeId }` | node handle | cloneable, equality = (Arc ptr, NodeId) |
| `CompiledSelector` | `PyCompiledSelector { inner: CompiledSelector }` | compiled selector | not constructible from Python |
| `SoupConfig` | `PySoupConfig` | 4 public fields | mutable, `Clone` |
| `PyTagIterator` | `{ children: Vec<PyTag>, index: AtomicUsize }` | cursor | internal, frozen, not in `__all__` or stub |

## 6. Edge Cases and Error Handling

| Case | Behavior | Source |
|---|---|---|
| Invalid selector | `ValueError("invalid selector at line L, column C: ...")` | `error.rs` |
| Missing attribute via `tag["x"]` | `KeyError` | `tag.rs` |
| Missing attribute via `get` | `None` | `tag.rs` |
| `from_file` missing / non-UTF-8 file | `ValueError("Failed to read file: ...")` | `soup.rs` |
| `from_file(pathlib.Path(...))` | `TypeError` from `&str` extraction (untested) | `soup.rs` |
| Negative `max_depth` / `n_threads` | `OverflowError` from usize extraction (untested) | `config.rs`, `lib.rs` |
| `n_threads=0` | passed to rayon (0 means default); not validated | `lib.rs` |
| Strict mode, no doctype or stray end tag | `ValueError` | core |
| Blank input | empty document | FR-PY-005 |
| Non-str item in `documents` | `TypeError` from `Vec<String>` extraction (untested) | `lib.rs` |
| Leaf `Tag` in boolean context | truthy (`__bool__` returns `True`); an empty `Soup` is falsy | `tag.rs` |
| `Tag.get(name, default)` | `default` returned unchanged when the attribute is missing | `tag.rs` |
| `Tag.matches(sel)` / `matches_compiled(c)` | tests the element against the whole document, `:scope` is the element | `tag.rs` |

## 7. Success Criteria

- SC-PY-001: `mise run py:test` passes on 3.11-3.15 and 3.15t, including shared cases.
- SC-PY-002: `test_stub_parity.py` passes (no public member missing from the stub).
- SC-PY-003: `mise run py:lint` (ruff check and format check) passes.
- SC-PY-004: `import scrape_rs` on 3.15t leaves the GIL disabled.

## 8. Agent Boundaries

- **Always**: keep `__init__.pyi` in sync with `src/*.rs`; keep Python semantics aligned with [[parity-matrix]]; document behavior changes in `CHANGELOG.md`.
- **Ask first**: changing exception types, changing `__eq__`/`__hash__` or truthiness, dropping an `abi3` target.
- **Never**: use `unsafe`, add `unwrap`/`expect` outside tests, expose mutable DOM, edit generated artifacts of other bindings.

## 9. Open Questions

> [!question] `preserve_whitespace` and `include_comments` never verified at binding level
> Tests only check that the fields round-trip; no binding test parses with them and inspects output.

> [!question] `from_file` accepts only `str`
> `path: &str` rejects `pathlib.Path`; stubs declare `str`. Errors are `ValueError`, not `OSError`/`FileNotFoundError`.

> [!question] Stub and runtime drift
> The stub omits `Soup.__str__` and `Tag.__str__` (inherited `object.__str__` typing is fine, but the runtime semantics are undocumented); `test_stub_parity.py` ignores dunder members and signatures. `PyTagIterator` is registered in `_core` but not stubbed.

> [!question] Misnamed tests
> `test_fragment_and_extraction.py::test_children_by_name_case_sensitive` asserts case-insensitive matching (2 matches for `SPAN`/`span`) and its comment says "HTML normalizes to lowercase"; it does not test the ASCII-case-insensitive lookup of the argument (only `test_acceptance_bindings.py` does).

> [!question] Documentation mismatches
> `docs/src/README.md` calls Python "Stable" and claims an "Identical API" across platforms, while `pyproject.toml` classifier is `Development Status :: 3 - Alpha`, the version is 0.3.0, and the API differs (see [[parity-matrix#8 Gaps summary]]). README performance numbers are not reproducible from the repo tests.

> [!question] Attribute order
> `Tag.attrs` order follows a `HashMap`; documentation implies a dict (insertion-ordered) but source order is lost.

## 10. See Also

- [[plan]], [[tasks]], [[parity-matrix]]
- [[../bindings-node/spec]], [[../bindings-wasm/spec]]
- [[../query/spec]], [[../parser/spec]], [[../dom/spec]], [[../parallel/spec]]
- `crates/scrape-py/README.md`, `docs/src/getting-started/quick-start.md`
