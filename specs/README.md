---
tags: [sdd, moc]
created: 2026-12-20
status: reverse-engineered
related: ["[[product/BRD]]", "[[product/SRS]]", "[[product/NFR]]"]
---

# scrape-rs Specifications (MOC)

Reverse-engineered SDD package for scrape-rs 0.3.0 (release/v0.3.0). Every requirement is grounded in code with file references; unticked tasks mark gaps and recommended follow-ups. The source code was not changed.

## Product level

- [[product/BRD]] business requirements
- [[product/SRS]] functional requirements index (ISO 29148)
- [[product/NFR]] quality requirements (ISO 25010)
- [[product/constitution]] engineering principles
- [[product/traceability]] requirement-to-code-and-test matrix
- [[product/findings]] discrepancies and defects register

## Capabilities

| Capability | Scope | spec | plan | tasks | FRs |
|---|---|---|---|---|---|
| dom | Arena DOM and typestate lifecycle | [[dom/spec]] | [[dom/plan]] | [[dom/tasks]] | 33 |
| parser | html5ever TreeSink parser, fragments, strict mode, max_depth | [[parser/spec]] | [[parser/plan]] | [[parser/tasks]] | 37 |
| query | CSS selectors, find/filter, explain, extraction | [[query/spec]] | [[query/plan]] | [[query/tasks]] | 38 |
| soup-api | Soup, SoupConfig, Tag, serialization, errors | [[soup-api/spec]] | [[soup-api/plan]] | [[soup-api/tasks]] | 43 |
| streaming | lol_html streaming parser | [[streaming/spec]] | [[streaming/plan]] | [[streaming/tasks]] | 26 |
| simd | memchr and scalar helpers behind the simd feature | [[simd/spec]] | [[simd/plan]] | [[simd/tasks]] | 17 |
| parallel | rayon batch parsing | [[parallel/spec]] | [[parallel/plan]] | [[parallel/tasks]] | 12 |
| cli | scrape binary, REPL, output formats | [[cli/spec]] | [[cli/plan]] | [[cli/tasks]] | 52 |
| bindings-python | PyO3 package plus cross-binding parity matrix | [[bindings-python/spec]] | [[bindings-python/plan]] | [[bindings-python/tasks]] | 30 |
| bindings-node | napi-rs package | [[bindings-node/spec]] | [[bindings-node/plan]] | [[bindings-node/tasks]] | 24 |
| bindings-wasm | wasm-bindgen package | [[bindings-wasm/spec]] | [[bindings-wasm/plan]] | [[bindings-wasm/tasks]] | 23 |
| build-ci | mise tasks, CI, fuzz, benches | [[build-ci/spec]] | [[build-ci/plan]] | [[build-ci/tasks]] | 33 |
| release | Tag-driven multi-registry release | [[release/spec]] | [[release/plan]] | [[release/tasks]] | 25 |

## Conventions

- IDs: `FR-<CAP>-NNN`, `NFR-<CAT>-<CAP>-NNN`, `US-<CAP>-NNN`, `T-<CAP>-NNN`.
- A task is ticked only when the behaviour exists in code and a test or code reading confirms it.
- Changes to an existing capability are expressed as deltas under `<capability>/changes/` (SDD delta model).
- Only the SDD workflow edits files under `specs/`.
