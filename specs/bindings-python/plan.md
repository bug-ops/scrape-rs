---
tags: [sdd, plan, bindings-python]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[tasks]]", "[[parity-matrix]]", "[[../bindings-node/plan]]", "[[../bindings-wasm/plan]]", "[[../product/SRS]]"]
---

# Plan: Python bindings (`scrape-py`)

## Architecture

```mermaid
flowchart LR
    PyUser[Python code] --> Init["scrape_rs/__init__.py + .pyi"]
    Init --> Core["scrape_rs._core (cdylib, PyO3 0.30)"]
    subgraph scrape-py
        Core --> PySoup
        Core --> PyTag
        Core --> PySel[PyCompiledSelector]
        Core --> PyCfg[PySoupConfig]
        Core --> Batch["parse_batch / compile_selector"]
        PySoup --> Err[error.rs IntoPyErr]
        PyTag --> Err
    end
    PySoup --> SC[scrape_core::Soup]
    PyTag --> SC
    Batch --> Par["scrape_core::parallel::parse_batch_with_config + rayon"]
```

`scrape-py` depends only on `scrape-core` (features `parallel`, `streaming`, `encoding`) and `rayon`; it never depends on sibling binding crates.

## Key Design Decisions

| Decision | What the code does | Why (evidence) | Source |
|---|---|---|---|
| Shared document ownership | `PySoup` and `PyTag` hold `Arc<Soup>`; a tag is `(Arc, NodeId)` | tags outlive the `Soup` name, safe across free-threaded threads | `soup.rs`, `tag.rs` |
| Pure-Python facade | `__init__.py` re-exports `_core` symbols, stub in `__init__.pyi` | maturin `python-source`, `module-name = scrape_rs._core` | `pyproject.toml` |
| Eager list results | navigation and queries return `Vec<PyTag>` (Python lists) | simple semantics, no lifetime coupling | `tag.rs` `wrap_all` |
| Frozen atomic iterator | `PyTagIterator` is `#[pyclass(frozen)]` with `AtomicUsize` cursor and `try_update` | threads sharing one iterator each get distinct items (test) | `tag.rs`, `test_free_threading.py` |
| GIL release | `py.detach(...)` around batch parsing | concurrency with other Python threads | `lib.rs` |
| Private pool per call | `ThreadPoolBuilder::new().num_threads(n)` when `n_threads` set | documented in docstring | `lib.rs` |
| Error unification | `QueryError` and `ParseError` map to `ValueError`; pool error to `RuntimeError` | single catchable type | `error.rs`, `lib.rs` |
| Alias methods | `select` = `find_all`; `ancestors` = `parents` | BeautifulSoup/cheerio ergonomics | `soup.rs`, `tag.rs` |
| `gil_used = false` | declared on the module | classes are Send + Sync, rustdoc comment on `core_module` | `lib.rs` |
| Hash from pointer and id | `DefaultHasher` over `Arc::as_ptr` and `NodeId` | equality and hash consistent | `tag.rs` |

## Project Structure

```
crates/scrape-py/
  Cargo.toml                 cdylib scrape_rs, pyo3 abi3-py311 + abi3t-py315, rayon, scrape-core[parallel,streaming,encoding]
  pyproject.toml             maturin, name fast-scrape, requires-python >=3.11, ruff, pytest
  python/scrape_rs/__init__.py   re-exports
  python/scrape_rs/__init__.pyi  type stubs (hand-written)
  python/scrape_rs/py.typed
  src/lib.rs  config.rs  error.rs  selector.rs  soup.rs  tag.rs
  tests/conftest.py test_soup.py test_tag.py test_navigation.py test_fragment_and_extraction.py
        test_batch.py test_acceptance_bindings.py test_free_threading.py test_stub_parity.py test_shared.py
```

## API Design

Public API: `Soup`, `Tag`, `CompiledSelector`, `SoupConfig`, `parse_batch`, `compile_selector`, `__version__` (full list in [[spec#3 Functional Requirements]] and [[parity-matrix]]). Build tasks: `mise run py:build` (`uv sync --locked` + `maturin develop`), `py:test`, `py:lint`.

## Testing Strategy

| Layer | Files | Coverage |
|---|---|---|
| Unit per class | `test_soup.py`, `test_tag.py` | properties, config, protocol |
| Navigation | `test_navigation.py` | parent/children/siblings/closest/ancestors |
| Fragment and extraction | `test_fragment_and_extraction.py` | fragments, compiled selectors, select_text/attr, text_nodes, filters |
| Batch | `test_batch.py` | order, threads, empty, independence |
| Acceptance | `test_acceptance_bindings.py` | issues #271, #275 (errors, parity) |
| Concurrency | `test_free_threading.py` | shared iterator, GIL stays disabled |
| Typing | `test_stub_parity.py` | public member parity runtime vs stub |
| Cross-binding | `test_shared.py` | `tests/shared/test_cases.json` |

Gaps: config flags behaviour, `RuntimeError` path, `TypeError` paths, non-`Tag` equality, `__bool__`, `pathlib.Path` input.

## Performance

Parsing and querying are native; per-call overhead is wrapper allocation (`PyTag` clone of `Arc` per element). `parse_batch` releases the GIL and uses rayon. No Python-side benchmarks exist in the crate (README tables cite external numbers; not reproducible from the repo).

## Security

- `unsafe_code = "deny"` workspace-wide; no `unsafe` in `scrape-py`.
- Stack safety: `max_depth` enforced by core (#321).
- File reading uses `std::fs::read_to_string` with the caller-supplied path (no sandboxing, by design).
- No cryptography in this crate (PQC n/a).

## Constitution Compliance

| Rule | Status |
|---|---|
| `unsafe_code` deny | compliant |
| no `unwrap`/`expect` outside tests | compliant in `src/` (clippy `unwrap_used`, `expect_used` warn) |
| `missing_docs` warn | pyclass items carry docstrings; `PyTag` helper methods have docs |
| pedantic + nursery clippy | `#[expect(clippy::needless_pass_by_value, reason = ...)]` on `parse_batch`; no bare `allow` |
| Type safety | `NodeId` newtype, typed `Option<PyTag>`; stubs typed |
| Python >= 3.11 syntax | pyproject `requires-python` |

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Stub drift for dunders and signatures | wrong type hints | extend `test_stub_parity.py` |
| Falsy leaf tags | silent logic bugs in user code | add `__bool__` (see tasks) |
| `parse_batch` without config | cannot parse strictly in batch | add parameter |
| `HashMap` attribute order | non-deterministic `attrs` ordering | document or sort |

## Contracts

| Symbol | Preconditions | Postconditions | Undefined / unspecified |
|---|---|---|---|
| `Soup(html, config=None)` | `html` is `str`; config is `SoupConfig` or None | returns immutable queryable document; empty doc for blank input | raises `ValueError` on strict violation or depth overflow; non-str raises `TypeError` |
| `Soup.from_file(path, config)` | `path` is `str` to readable UTF-8 file | as constructor | `ValueError` if unreadable; `os.PathLike` unsupported |
| `Soup.parse_fragment(html, context, config)` | `context` is a valid element name or None | fragment document; no html/body wrapper | unknown context behavior is core-defined |
| `Soup.find/find_all/select` | valid selector | document-order results; `find` returns first | `ValueError` on invalid selector |
| `Soup.select_text/select_attr` | valid selector | one entry per match; `None` for missing attribute | `ValueError` on invalid selector |
| `Soup.root/title/text/to_html/__len__` | none | pure reads | `len` is node count (all node kinds), not element count |
| `Tag.*` navigation | tag from a live soup | element-only results; lists are snapshots | no mutation of DOM possible |
| `Tag.closest(sel)` | valid selector | nearest ancestor match, never self | `ValueError` on invalid selector |
| `Tag.__eq__/__hash__` | other is `Tag` | equal iff same `Soup` instance and node id; hash consistent | non-Tag operand: PyO3 returns `NotImplemented` (untested) |
| `Tag.__iter__` | none | returns snapshot iterator; thread-safe | iterator exhausted stays exhausted |
| `compile_selector(s)` | `s` str | reusable immutable `CompiledSelector` | `ValueError` on invalid selector |
| `parse_batch(docs, n_threads)` | `docs` is `list[str]` | order preserved; GIL released; default config | first failing index reported; `RuntimeError` on pool failure; `n_threads` negative -> `OverflowError` |
| `SoupConfig` | ints within `usize`/bool | independent mutable copy per construction | negative `max_depth` -> `OverflowError` |
