---
tags: [sdd, moc]
created: 2026-12-20
status: reverse-engineered
related: ["[[product/BRD]]", "[[product/SRS]]", "[[product/NFR]]"]
---

# scrape-rs Specifications (MOC)

Reverse-engineered SDD package for scrape-rs, written at 0.3.0 and synced to 0.4.0 (release/v0.4.0). Every requirement is grounded in code with file references; unticked tasks mark gaps and recommended follow-ups. Changes since 0.3.0 are recorded as deltas under each capability.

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
| dom | Arena DOM and typestate lifecycle | [[dom/spec]] | [[dom/plan]] | [[dom/tasks]] | 32 |
| parser | html5ever TreeSink parser, fragments, strict mode, max_depth | [[parser/spec]] | [[parser/plan]] | [[parser/tasks]] | 45 |
| query | CSS selectors, find/filter, explain, extraction | [[query/spec]] | [[query/plan]] | [[query/tasks]] | 47 |
| soup-api | Soup, SoupConfig, Tag, serialization, errors | [[soup-api/spec]] | [[soup-api/plan]] | [[soup-api/tasks]] | 46 |
| streaming | lol_html streaming parser | [[streaming/spec]] | [[streaming/plan]] | [[streaming/tasks]] | 37 |
| parallel | rayon batch parsing | [[parallel/spec]] | [[parallel/plan]] | [[parallel/tasks]] | 11 |
| cli | scrape binary, REPL, output formats | [[cli/spec]] | [[cli/plan]] | [[cli/tasks]] | 61 |
| bindings-python | PyO3 package plus cross-binding parity matrix | [[bindings-python/spec]] | [[bindings-python/plan]] | [[bindings-python/tasks]] | 35 |
| bindings-node | napi-rs package | [[bindings-node/spec]] | [[bindings-node/plan]] | [[bindings-node/tasks]] | 30 |
| bindings-wasm | wasm-bindgen package | [[bindings-wasm/spec]] | [[bindings-wasm/plan]] | [[bindings-wasm/tasks]] | 27 |
| build-ci | mise tasks, CI, fuzz, benches | [[build-ci/spec]] | [[build-ci/plan]] | [[build-ci/tasks]] | 38 |
| release | Tag-driven multi-registry release | [[release/spec]] | [[release/plan]] | [[release/tasks]] | 27 |

## Drafts

| Draft | Scope | Issue | Documents |
|---|---|---|---|
| agent-skill | Agent Skill for consumers of the `scrape` CLI | #480 | [[agent-skill/spec]] |
| cli: scoped record extraction | Per-record field extraction in the CLI | #481 | [[cli/changes/scoped-record-extraction/spec]], [[cli/changes/scoped-record-extraction/plan]] |

The `simd` capability is retired ([[simd/spec]]).

## Conventions

- IDs: `FR-<CAP>-NNN`, `NFR-<CAT>-<CAP>-NNN`, `US-<CAP>-NNN`, `T-<CAP>-NNN`.
- A task is ticked only when the behaviour exists in code and a test or code reading confirms it.
- Changes to an existing capability are expressed as deltas under `<capability>/changes/` (SDD delta model).
- Only the SDD workflow edits files under `specs/`.
