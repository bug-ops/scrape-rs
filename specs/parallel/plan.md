---
tags: [sdd, plan, parallel]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[tasks]]", "[[../product/SRS]]", "[[../parser/spec]]"]
---

# Parallel Batch Parsing Implementation Plan

Paths relative to `crates/scrape-core/`.

## Architecture

```mermaid
graph TD
    Caller[Caller / binding] --> PB[parse_batch]
    Caller --> PO[parse_batch_owned]
    Caller --> PC[parse_batch_with_config]
    PB --> Span[batch_span tracing debug span]
    PO --> Span
    PC --> Span
    PB --> Rayon[rayon par_iter map collect - global pool]
    PO --> Rayon
    PC --> Rayon
    Rayon --> Parse[Soup::parse]
    Rayon --> ParseCfg[Soup::parse_with_config + config.clone]
    Parse -->|error => Soup::empty| Out1[Vec Soup]
    ParseCfg --> Out2[Vec ParseResult Soup]
    Py[scrape-py: scoped ThreadPool + GIL release] --> PC
    Node[scrape-node parseBatch] --> PC
    CLI[scrape-cli process_files: own rayon] -. not this module .- Rayon
```

## Key Design Decisions

| Decision | What the code does | File |
|----------|--------------------|------|
| Rayon `par_iter().map().collect()` | Indexed collect preserves order for free | `parallel/batch.rs` |
| Global thread pool | No pool parameter; callers install their own pool (Python does) | `batch.rs`, `crates/scrape-py/src/lib.rs` |
| Two result styles | Lenient `Vec<Soup>` and strict `Vec<ParseResult<Soup>>` | `batch.rs` |
| Config cloned per document | `config.clone()` inside the map | `batch.rs:parse_batch_with_config` |
| Shared `batch_span` | One debug span and debug event per call | `batch.rs` |
| `tracing` coupled to feature | `parallel = ["dep:rayon","dep:tracing"]` | `Cargo.toml:45` |
| Module compiled only with feature | `#[cfg(feature = "parallel")]` on `mod batch` and `pub use` | `parallel/mod.rs`, `lib.rs:78` |

## Project Structure

```
src/parallel/mod.rs     docs, cfg-gated re-exports
src/parallel/batch.rs   parse_batch, parse_batch_owned, parse_batch_with_config, batch_span, 13 unit tests
tests/acceptance_271.rs per-document error reporting (parallel test at the end)
benches/batch_processing.rs  small/medium/large/mixed/query-after-parse
../scrape-py/src/lib.rs      parse_batch with n_threads
../scrape-node/src/batch.rs  parseBatch(documents, config?)
```

## API Design

```rust
pub fn parse_batch(documents: &[&str]) -> Vec<Soup>
pub fn parse_batch_owned(documents: &[String]) -> Vec<Soup>
pub fn parse_batch_with_config(documents: &[&str], config: &SoupConfig) -> Vec<ParseResult<Soup>>
```

All are `#[must_use]`; `Soup` must be `Send` (it is built on Rayon workers and returned to the caller).

## Testing Strategy

- Unit (`batch.rs`): basic, order (100), whitespace config, max_depth (length only), owned, empty, single, complex docs, large batch (1000), malformed, memory stress (100 x 100 KB), concurrent callers (4 threads), unicode, mixed sizes.
- Acceptance: `tests/acceptance_271.rs::test_parse_batch_with_config_reports_each_document_in_order`.
- Doc-tests: all three functions have examples wrapped in an uncalled `fn example()` guarded by `cfg(feature = "parallel")` (assertions do not run).
- Gaps: panic propagation, strict-mode error per slot, default-depth overflow in `parse_batch`, tracing span emission, speedup assertion.

## Performance

Benchmarks in `benches/batch_processing.rs`. Costs: one `SoupConfig::clone` per document in the configured variant; Rayon task overhead for tiny inputs. No size-based sequential fallback exists.

## Security

Unbounded batch size and per-document size; `max_depth` (via config) limits stack-based recursion per document. No `unsafe`, no I/O, no cryptography. Panics propagate to the caller.

## Constitution Compliance

| Rule | Status |
|------|--------|
| `unsafe_code = deny` | Compliant |
| No `unwrap`/`expect` in library code | Compliant (doc examples and tests use them) |
| `missing_docs` | All three functions documented with examples |
| pedantic/nursery clippy | Enforced in CI |
| PQC | N/A |

## Risks

| Risk | Impact | Mitigation |
|------|--------|-----------|
| Lenient variants swallow errors | Silent empty documents | Deprecate/remove or document; return results |
| Unverified scaling claims | Misleading docs | Soften or gate on bench evidence |
| Binding divergence (threads/config) | Surprising behavior | Align or document |
| Global pool contention in services | Latency | Use `ThreadPool::install` |

## Contracts

| Item | Preconditions | Postconditions | Undefined / unspecified |
|------|---------------|----------------|-------------------------|
| `parse_batch(documents)` | `parallel` enabled; slices valid UTF-8 (`&str`) | `len` equals input; element `i` is `Soup::parse(documents[i])`; failures become empty `Soup`; never returns `Err` | Execution order and thread assignment are unspecified; panics inside parsing propagate |
| `parse_batch_owned(documents)` | as above | as `parse_batch`; strings untouched | - |
| `parse_batch_with_config(documents, config)` | as above | `len` equals input; element `i` is `Soup::parse_with_config(documents[i], config.clone())` | Which element reports first on multiple failures is not defined for callers that short-circuit (bindings report the lowest index because they iterate in order) |
| `batch_span` (private) | tracing subscriber optional | span entered until dropped at function end | - |
