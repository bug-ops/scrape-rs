---
tags: [sdd, brd, product]
created: 2026-12-20
status: reverse-engineered
related: ["[[SRS]]", "[[NFR]]", "[[traceability]]", "[[findings]]", "[[../README]]"]
---

# BRD: scrape-rs (fast-scrape) HTML Parsing and Querying Toolkit

> [!warning] Provenance
> This BRD is reverse-engineered from the repository at version 0.2.14 (plus the `[Unreleased]` changes in `CHANGELOG.md`). Business intent is inferred from `README.md`, `CLAUDE.md`, package manifests and the mdBook in `docs/src`. Inferences are marked as assumptions.

## 1. Problem Statement

Scraping and transforming HTML is a hot path in data pipelines, crawlers and tooling. Incumbent libraries are either slow, tied to one language, or built on reference-counted DOMs. Teams that work in Rust, Python and JavaScript end up with different libraries and different semantics per language.

## 2. Business Objectives

| ID | Objective | Evidence in repo |
|----|-----------|------------------|
| BO-1 | One fast, memory-efficient HTML5 parsing and CSS-selector core | `crates/scrape-core` (arena DOM, html5ever, `selectors`) |
| BO-2 | The same behaviour from Rust, Python, Node.js, browsers (WASM) and a CLI | `crates/scrape-py`, `scrape-node`, `scrape-wasm`, `scrape-cli` |
| BO-3 | Familiar ergonomics for BeautifulSoup and Cheerio users | `Soup`/`Tag` API, `.claude/rules/continuous-improvement.md` reference projects |
| BO-4 | Safe processing of untrusted HTML (no `unsafe`, bounded nesting depth) | `Cargo.toml` workspace lints, `max_depth` |
| BO-5 | Trustworthy distribution (crates.io, PyPI, npm) with reproducible CI | `.github/workflows`, `.config/mise` |

## 3. Stakeholders and Users

| Stakeholder | Interest |
|-------------|----------|
| Rust library consumers | `scrape-core` API stability and speed |
| Python data engineers | `fast-scrape` wheels, typed stubs, free-threaded support |
| Node.js and browser developers | `@fast-scrape/node`, `@fast-scrape/wasm` packages with TypeScript types |
| Shell and pipeline users | `scrape` CLI with json/csv/text/html output |
| Maintainer | Low-friction CI, release automation, dependency hygiene |

## 4. Scope

In scope: parsing (documents and fragments), CSS selector querying, DOM navigation, serialization, a streaming parser, batch parsing, the CLI, the three language bindings, build, CI and release.

Out of scope: JavaScript execution, network crawling beyond the CLI's single-URL fetch, DOM mutation API for end users (mutators are crate-private after build), XPath.

## 5. Capability Map

| Capability | Spec |
|------------|------|
| DOM and typestate lifecycle | [[../dom/spec]] |
| HTML5 parser | [[../parser/spec]] |
| Selectors and extraction | [[../query/spec]] |
| Soup/Tag API, serialization, errors | [[../soup-api/spec]] |
| Streaming parser | [[../streaming/spec]] |
| SIMD helpers | [[../simd/spec]] |
| Parallel batch parsing | [[../parallel/spec]] |
| CLI | [[../cli/spec]] |
| Python, Node.js, WASM bindings | [[../bindings-python/spec]], [[../bindings-node/spec]], [[../bindings-wasm/spec]] |
| Build and CI | [[../build-ci/spec]] |
| Release | [[../release/spec]] |

## 6. Success Metrics (as stated by the project, partly unverified)

| Metric | Claim source | Status |
|--------|--------------|--------|
| Faster than BeautifulSoup4 and Cheerio | `README.md`, `docs/src` | Not measured in CI; claims differ between README and book (see [[findings]]) |
| WASM bundle size budget | `release.yml` warns above 512000 bytes | Warning only |
| Streaming memory | CHANGELOG/CLAUDE.md claim O(1) | Contradicted by code docs ([[../streaming/spec]]) |

## 7. Assumptions

> [!warning] Assumptions
> - A-1: The project is pre-1.0 (0.2.14), so breaking changes are allowed but recorded in `CHANGELOG.md` under Breaking Changes.
> - A-2: Dual license MIT OR Apache-2.0 applies to every published package.
> - A-3: Supported toolchain floor is Rust 1.100, Python 3.11+, per the `[Unreleased]` changelog.

## 8. Constraints

- `unsafe_code = "deny"` workspace-wide; no `unwrap`/`expect` outside tests (warned).
- Bindings depend only on `scrape-core`, never on each other.
- WASM is single-threaded: no `parallel` feature.

## 9. Open Business Questions

> [!question] See [[findings]]
> Unmeasured performance claims, inconsistent browser-support claims, stale contributor and release documentation, and no written MSRV policy.
