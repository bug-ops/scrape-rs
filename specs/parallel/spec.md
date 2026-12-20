---
tags: [sdd, spec, parallel]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[../product/SRS]]", "[[../parser/spec]]", "[[../simd/spec]]", "[[../streaming/spec]]"]
---

# Parallel Batch Parsing Specification

## 1. Overview

### Problem

Parsing many independent HTML documents sequentially leaves CPU cores idle. Bindings and the CLI need a shared way to parse a batch concurrently while keeping input order and reporting per-document failures.

### Goal

The `parallel` feature (`parallel = ["dep:rayon", "dep:tracing"]`, `crates/scrape-core/Cargo.toml:45`) exposes `scrape_core::parallel::{parse_batch, parse_batch_owned, parse_batch_with_config}`, implemented as a Rayon `par_iter().map(..).collect()` over `Soup::parse` / `Soup::parse_with_config`, wrapped in a `tracing` debug span. Results always have the input's length and order.

Implementation: `crates/scrape-core/src/parallel/{mod.rs,batch.rs}`.

### Out of Scope

- Thread-pool management in core: the global Rayon pool is used. Python builds a scoped pool for `n_threads` (`crates/scrape-py/src/lib.rs:46-70`); the CLI has its own `process_files` (`crates/scrape-cli/src/batch.rs`, not this module).
- Parallelism inside one document; streaming ([[../streaming/spec]]).
- Parallel queries across documents.
- WASM: bindings parse sequentially and do not enable `parallel` (`crates/scrape-wasm/src/lib.rs:65-75`).
- Node.js `parseBatch` calls `parse_batch_with_config` and therefore runs on the global pool without a thread-count option.

## 2. User Stories

### US-PAR-001: Parse many documents quickly
**AS A** Rust user with many pages
**I WANT** `parse_batch(&[&str])`
**SO THAT** documents are parsed on all cores and results line up with the inputs.
- **GIVEN** 100 documents `<div>{i}</div>` **WHEN** `parse_batch` is called **THEN** result `i` finds `div` text `i`.

### US-PAR-002: Know which document failed
**AS A** developer using limits (`max_depth`, strict mode)
**I WANT** a `Vec<ParseResult<Soup>>`
**SO THAT** a bad document does not hide the others.
- **GIVEN** `[ok, too_deep, ok]` with `max_depth = 5` **WHEN** `parse_batch_with_config` is called **THEN** results are `Ok, Err(MaxDepthExceeded), Ok`.

### US-PAR-003: Batch from owned strings
**AS A** user holding `Vec<String>`
**I WANT** `parse_batch_owned(&[String])`
**SO THAT** I do not build a `Vec<&str>` first.

### US-PAR-004: Observe batches
**AS A** operator
**I WANT** a `parse_batch` debug span with the document count
**SO THAT** batch timings are visible in traces.

## 3. Functional Requirements

Test locations: in-file tests in `crates/scrape-core/src/parallel/batch.rs` and `crates/scrape-core/tests/acceptance_271.rs`; all need `--features parallel`.

### FR-PAR-001: Batch parse with defaults
WHEN `parse_batch(documents)` is called, THE SYSTEM SHALL parse each `&str` with `Soup::parse` in parallel and return `Vec<Soup>` of equal length.
**Priority**: must
**Source**: `crates/scrape-core/src/parallel/batch.rs:parse_batch`
**Verified by**: `batch.rs::tests::test_parse_batch_basic`, `test_parse_batch_complex_documents`, `test_parse_batch_unicode_content`

### FR-PAR-002: Order preservation
WHEN the batch contains N documents, THE SYSTEM SHALL return result `i` for input `i` for all `i < N`.
**Priority**: must
**Source**: `batch.rs` (indexed `par_iter` + `collect`)
**Verified by**: `test_parse_batch_order_preserved` (100 docs), `test_parse_batch_large_batch` (1000 docs), `test_parse_batch_mixed_document_sizes`

### FR-PAR-003: Empty and single batches
WHEN `documents` is empty, THE SYSTEM SHALL return an empty `Vec`; WHEN it has one element, it SHALL return one `Soup`.
**Priority**: must
**Source**: `batch.rs`
**Verified by**: `test_parse_batch_empty`, `test_parse_batch_single_document`

### FR-PAR-004: Configured batch with per-document results
WHEN `parse_batch_with_config(documents, &config)` is called, THE SYSTEM SHALL clone `config` per document, call `Soup::parse_with_config` and return `Vec<ParseResult<Soup>>` in input order, with each failure (for example `ParseError::MaxDepthExceeded`, strict `MalformedHtml`) isolated to its slot.
**Priority**: must
**Source**: `batch.rs:parse_batch_with_config`
**Verified by**: `tests/acceptance_271.rs::test_parse_batch_with_config_reports_each_document_in_order`; `batch.rs::tests::test_parse_batch_with_config_preserves_whitespace`; `test_parse_batch_with_config_max_depth` asserts length only

### FR-PAR-005: Owned-string batch
WHEN `parse_batch_owned(documents)` is called with `&[String]`, THE SYSTEM SHALL behave as `parse_batch` over the string slices without consuming the strings.
**Priority**: should
**Source**: `batch.rs:parse_batch_owned`
**Verified by**: `test_parse_batch_owned`

### FR-PAR-006: Lenient default parsing swallows errors
WHEN `parse_batch` or `parse_batch_owned` encounters a document that `Soup::parse_with_config` would reject, THE SYSTEM SHALL return an empty `Soup` for that document (via `Soup::parse`, `unwrap_or_else(|_| Self::empty())`, `crates/scrape-core/src/soup.rs:173`) and report no error. With `SoupConfig::default()` no failure is possible unless the default `max_depth` is exceeded.
**Priority**: must
**Source**: `batch.rs:parse_batch`, `soup.rs:Soup::parse`
**Verified by**: `test_parse_batch_with_malformed_html` (malformed HTML recovers; empty string yields empty soup); depth-exceeded default behavior: none found

### FR-PAR-007: Malformed and empty documents do not abort the batch
WHEN a batch contains unclosed, deeply nested or empty documents, THE SYSTEM SHALL parse every document and return all results.
**Priority**: must
**Source**: `batch.rs`
**Verified by**: `test_parse_batch_with_malformed_html` (asserts results[0..3]; the empty-string result (index 4) is not asserted)

### FR-PAR-008: Thread safety and concurrent callers
WHEN several threads call `parse_batch` concurrently, THE SYSTEM SHALL return correct results to each caller.
**Priority**: must
**Source**: `batch.rs` (no shared mutable state; Rayon global pool)
**Verified by**: `test_parse_batch_concurrent_calls` (4 threads x 3 docs)

### FR-PAR-009: Large-input handling
WHEN 100 documents of 100,000 characters are parsed in one call, THE SYSTEM SHALL return all documents with intact text.
**Priority**: should
**Source**: `batch.rs`
**Verified by**: `test_parse_batch_memory_stress` (checks correctness, not memory)

### FR-PAR-010: Tracing span
WHEN any batch function is called, THE SYSTEM SHALL enter a `parse_batch` debug span with a `documents` field and emit a debug event "parsing batch" for the duration of the call.
**Priority**: could
**Source**: `batch.rs:batch_span`
**Verified by**: none found

### FR-PAR-011: Feature gating and re-export
WHERE `parallel` is disabled, THE SYSTEM SHALL compile neither `scrape_core::parallel` nor `rayon`/`tracing` (optional deps); where enabled, the three functions are exported from `scrape_core::parallel`.
**Priority**: must
**Source**: `crates/scrape-core/src/lib.rs:78-79`, `parallel/mod.rs`, `Cargo.toml:29,32,45`
**Verified by**: CI feature matrix; no dedicated test

### FR-PAR-012: Binding consumers surface per-document errors
WHERE Python or Node.js call `parse_batch_with_config`, THE SYSTEM SHALL report the first failing document index (`"document {index}: {e}"`) as `ValueError` / `InvalidArg`; Python SHALL release the GIL and optionally run on a scoped pool of `n_threads`.
**Priority**: should
**Source**: `crates/scrape-py/src/lib.rs:46-80`, `crates/scrape-node/src/batch.rs:35-47`
**Verified by**: binding test suites (crates/scrape-py, crates/scrape-node; not reviewed here); none in core

## 4. Non-Functional Requirements

### NFR-PERF-PAR-001: Scaling claim is unmeasured
`parse_batch` docs state "near-linear" speedup (3.5-4x on 4 cores) and CHANGELOG.md:363 repeats it. `benches/batch_processing.rs` (small/medium/large/mixed documents, query after parse) measures it but no test or CI gate asserts speedup. Treat as an expectation, not a guarantee.

### NFR-PERF-PAR-002: Small-batch overhead
For small documents or batches Rayon overhead can exceed gains (documented in `parse_batch` docs).

### NFR-REL-PAR-001: Panics propagate
A panic in a parse closure propagates through Rayon to the caller (standard Rayon behavior; no `catch_unwind`). Not tested.

### NFR-REL-PAR-002: Determinism
Output order and contents SHALL be independent of scheduling (each document parsed independently).

### NFR-SEC-PAR-001: Resource exhaustion
Batch size and total memory are unbounded; callers cap inputs. `max_depth` applies per document via config.

### NFR-MNT-PAR-001: DRY helper
`batch_span` is shared by all three functions.

### NFR-POR-PAR-001: Native only
Docs (`parallel/mod.rs`) say the feature is for native platforms; WASM must not enable it.

### NFR-COM-PAR-001: Global pool
Core uses Rayon's global pool; callers needing a custom size wrap calls in `ThreadPool::install` (as Python does).

## 5. Data Model

| Item | Type |
|------|------|
| `parse_batch(&[&str]) -> Vec<Soup>` | infallible |
| `parse_batch_owned(&[String]) -> Vec<Soup>` | infallible |
| `parse_batch_with_config(&[&str], &SoupConfig) -> Vec<ParseResult<Soup>>` | per-document `Result<Soup, ParseError>` |
| `batch_span(usize) -> EnteredSpan` | private |

No new types. Config type: `SoupConfig` (see [[../parser/spec]]).

## 6. Edge Cases and Error Handling

| Case | Behavior | Evidence |
|------|----------|----------|
| Empty batch | `[]` | `test_parse_batch_empty` |
| Empty/whitespace document | Empty `Soup` | `Soup::parse_with_config`; `test_parse_batch_with_malformed_html` (index 4 unasserted) |
| Document exceeds `max_depth` (configured) | `Err(MaxDepthExceeded)` at that index only | `acceptance_271.rs` |
| Default `parse_batch` with unparseable doc | Silent empty `Soup` | code (`soup.rs:173`) |
| Mixed sizes | Order kept | `test_parse_batch_mixed_document_sizes` |
| 1000 documents | Order kept | `test_parse_batch_large_batch` |
| Panic inside a parse | Propagates to caller | Rayon semantics; untested |
| `max_depth` test with 2 | length asserted only | `test_parse_batch_with_config_max_depth` |

## 7. Success Criteria

- SC-PAR-001: For any batch, `result.len() == documents.len()` and result `i` equals sequential `Soup::parse(documents[i])` in observable content.
- SC-PAR-002: `parse_batch_with_config` reports each failure at its own index.
- SC-PAR-003: `cargo nextest run -p scrape-core --features parallel` passes `batch.rs` tests and `acceptance_271.rs`.

## 8. Agent Boundaries

**Always**: preserve input order; keep per-document error isolation in the configured variant; keep rayon/tracing optional.
**Ask first**: changing the default functions to return `Result`; adding thread-count parameters; moving to a custom pool; enabling `parallel` for WASM.
**Never**: share mutable state between documents; add `unsafe`; claim speedups in docs without benchmark evidence; edit source while only reverse-engineering specs.

## 9. Open Questions

> [!question] Infallible functions hide parse errors
> `parse_batch` / `parse_batch_owned` return `Vec<Soup>` and map any failure to an empty document, while `parse_batch_with_config` returns results. CHANGELOG #321 made the configured variant fallible but left these. With default config the default `max_depth` can still be exceeded. Severity: medium (silent data loss; API inconsistency). [NEEDS CLARIFICATION: intended to stay lenient?]

> [!question] Weak test for configured depth
> `test_parse_batch_with_config_max_depth` only asserts `results.len() == 2` although the doc comment implies depth behavior; `acceptance_271.rs` covers it properly. Severity: low (redundant weak test).

> [!question] Feature-gate docs mention outdated version
> `parallel/mod.rs` shows `scrape-core = { version = "0.1", features = ["parallel"] }`; other docs use `0.2` (`simd/mod.rs`, README.md:199). Severity: low.

> [!question] Speedup claims
> `parse_batch` docs ("3.5-4x on a 4-core system") and CHANGELOG.md:363 ("near-linear") have no supporting assertion. Severity: low.

> [!question] Index-0 empty document not asserted
> `test_parse_batch_with_malformed_html` ignores the result for the empty string. Severity: low.

> [!question] Inconsistent binding behavior
> Python honors `n_threads`; Node.js `parseBatch(documents, config?)` has no thread option; WASM `parseBatch` is sequential and ignores config; CLI uses its own `process_files`. [NEEDS CLARIFICATION: is parity intended?]

## 10. See Also

[[plan]] · [[tasks]] · [[../parser/spec]] · [[../streaming/spec]] · [[../simd/spec]] · `crates/scrape-core/benches/batch_processing.rs` · `crates/scrape-cli/src/batch.rs`
