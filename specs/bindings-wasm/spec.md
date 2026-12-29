---
tags: [sdd, spec, bindings-wasm]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[../bindings-python/parity-matrix]]", "[[../bindings-python/spec]]", "[[../bindings-node/spec]]", "[[../product/SRS]]"]
---

# Specification: WebAssembly bindings (`@fast-scrape/wasm`)

Reverse-engineered from `crates/scrape-wasm` at workspace version 0.3.0 (wasm-bindgen 0.2). Cross-binding comparison: [[../bindings-python/parity-matrix]].

## 1. Overview

### Problem
Browser, Deno and edge-runtime code needs the same HTML parsing and CSS selection as the native bindings without a server round trip.

### Goal
Expose `scrape-core` (features `streaming` and `encoding`; no `parallel`) through wasm-bindgen as the ES-module package `@fast-scrape/wasm` built with `wasm-pack --target web`.

### Out of Scope
- Threads (WASM is single-threaded; use Web Workers with separate instances).
- File system access (`fromFile` does not exist), mutation of a parsed document.
- SIMD builds: `hasSimdSupport()`, the `build:simd` script and `--enable-simd` were removed (#336).

## 2. User Stories

### US-WASM-001: Parse in the browser
AS A web developer I WANT `await init(); new Soup(html)` SO THAT I query HTML client-side with CSS selectors.
- GIVEN the module is initialized WHEN I call `soup.find("div.item")` THEN I receive a `Tag` or `undefined`.

### US-WASM-002: Edge runtime use
AS A Cloudflare Workers or Deno user I WANT an ES module with explicit `init()` SO THAT I control when the `.wasm` loads.
- GIVEN `import init, { Soup }` WHEN I await `init()` THEN classes are usable.

### US-WASM-003: Typed API
AS A TypeScript user I WANT declarations SO THAT queries are type checked.
- GIVEN the package WHEN I compile THEN `pkg/scrape_wasm.d.ts` resolves.

## 3. Functional Requirements

### FR-WASM-001: Module initialization
WHEN the module is loaded THE SYSTEM SHALL run the `#[wasm_bindgen(start)]` function `init()` which installs `console_error_panic_hook` when the default feature `console_error_panic_hook` is enabled; consumers SHALL call the default-exported async initializer before using other exports.
**Priority**: must
**Source**: `crates/scrape-wasm/src/lib.rs` (`init`), `Cargo.toml` (`[features]`), `js/index.d.ts` (`init(): void`, `default function initWasm()`)
**Verified by**: none found (panic hook has no test)

### FR-WASM-002: SoupConfig class
WHEN `new SoupConfig()` is called THE SYSTEM SHALL create an object with defaults `maxDepth=512` (u32), `strictMode=false`, `preserveWhitespace=false`, `includeComments=false`, `maxAttributes=1024`, `maxExtraNodes=100000` and read/write accessors for each.
**Priority**: must
**Source**: `src/config.rs`
**Verified by**: `crates/scrape-wasm/tests/web.rs::test_soup_config_default`, `::test_soup_config_setters`

### FR-WASM-003: Soup constructor
WHEN `new Soup(html, config?)` is called THE SYSTEM SHALL parse via `Soup::parse_with_config` and throw an `Error` whose message is the core error text on strict violation or a passed limit (depth, attributes, nodes).
**Priority**: must
**Source**: `src/soup.rs` (`Soup::new`)
**Verified by**: `tests/acceptance.rs::test_soup_new_strict_mode_malformed_is_an_error`, `::test_soup_new_max_depth_exceeded_is_an_error`, `tests/web.rs::test_soup_new`, `::test_soup_with_config`

### FR-WASM-004: Blank input
WHEN the input is empty or whitespace-only THE SYSTEM SHALL return an empty document.
**Priority**: must
**Source**: core `Soup::parse_with_config`
**Verified by**: `tests/web.rs::test_empty_html`, shared case `parse_empty`

### FR-WASM-005: parseFragment
WHEN `Soup.parseFragment(html, context?, config?)` is called THE SYSTEM SHALL parse a fragment in the context element (default `"body"`) without html/body wrappers.
**Priority**: must
**Source**: `src/soup.rs` (`parse_fragment`)
**Verified by**: `tests/web.rs::test_parse_fragment_*` (empty, text_only, simple, nested, no_wrapper, with_context_body, with_context_table, with_context_tbody, multiple_roots, preserves_attributes). Fragment `max_depth` error: none found.

### FR-WASM-006: Document queries
WHEN `find`, `findAll`, `select` are called on `Soup` THE SYSTEM SHALL return `Tag | undefined` or `Tag[]` in document order; `select` aliases `findAll`; an invalid selector throws.
**Priority**: must
**Source**: `src/soup.rs`
**Verified by**: `tests/web.rs::test_soup_find`, `::test_soup_find_not_found`, `::test_soup_find_invalid_selector`, `::test_soup_find_all`, `::test_soup_select`

### FR-WASM-007: Error messages
WHEN a query, parse or compile error occurs THE SYSTEM SHALL throw a `JsError` whose message is `e.to_string()` of the core error (selector errors read `invalid selector[ at <position>]: <message>`), the same text as in Python and Node. Arguments of the wrong type SHALL throw a `TypeError` and a `maxDepth` that is not an integer in `0..=u32::MAX` a `RangeError`, leaving the module usable.
**Priority**: should
**Source**: `src/soup.rs`, `src/tag.rs`, `src/selector.rs`
**Verified by**: `tests/web.rs` assert `is_err()` only; message text not tested

### FR-WASM-008: CompiledSelector
WHEN `CompiledSelector.compile(selector)` is called THE SYSTEM SHALL return an object with `source`, throwing on invalid syntax; the constructor is not publicly constructible from JS (declared `private constructor()` in `js/index.d.ts`); `Soup` and `Tag` accept it in `findCompiled` / `selectCompiled`.
**Priority**: must
**Source**: `src/selector.rs`, `src/soup.rs`, `src/tag.rs`
**Verified by**: `tests/web.rs::test_compiled_selector_*`, `::test_find_compiled`, `::test_select_compiled`, `::test_tag_find_compiled`, `::test_tag_select_compiled`

### FR-WASM-009: Bulk extraction
WHEN `selectText` / `selectAttr` are called on `Soup` or `Tag` THE SYSTEM SHALL return `string[]` and an array in which a missing attribute is `undefined` (the array holds `JsValue`).
**Priority**: must
**Source**: `src/soup.rs`, `src/tag.rs`
**Verified by**: `tests/web.rs::test_select_text_*`, `::test_select_attr_*`, `::test_tag_select_text`, `::test_tag_select_attr`

### FR-WASM-010: Soup getters
WHEN `root`, `title`, `text`, `length` are read and `toHtml()` called THE SYSTEM SHALL return `Tag | undefined`, `string | undefined`, `string`, node count (u32, saturating) and serialized HTML.
**Priority**: must
**Source**: `src/soup.rs`
**Verified by**: `tests/web.rs::test_soup_title`, `::test_soup_title_missing`, `::test_soup_text`, `::test_soup_to_html`, `::test_soup_length`

### FR-WASM-011: Tag content getters
WHEN `name`, `text`, `innerHTML`, `outerHTML` are read THE SYSTEM SHALL return tag name (`string | undefined`), text, inner and outer HTML.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/web.rs::test_tag_name`, `::test_tag_text`, `::test_tag_inner_html`, `::test_tag_outer_html`

### FR-WASM-012: Attributes and classes
WHEN `get(name)` / `attr(name)` (alias), `hasAttr`, `hasClass`, `classes` and `attrs` are used THE SYSTEM SHALL return the value or `undefined`, booleans, class tokens, and a fresh plain `Object` of attributes (key insertion follows the attribute map order). An attribute named `__proto__` SHALL be an own data property that leaves the prototype unchanged.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/web.rs::test_tag_get_attribute`, `::test_tag_attr_alias`, `::test_tag_has_attr`, `::test_tag_has_class`, `::test_tag_classes`. `attrs` object contents: none found., `crates/scrape-wasm/tests/accept_447.test.mjs`

### FR-WASM-013: Navigation getters
WHEN `parent`, `children`, `nextSibling`, `prevSibling`, `descendants` are read THE SYSTEM SHALL return elements only.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/web.rs::test_tag_parent`, `::test_tag_children`, `::test_tag_next_sibling`, `::test_tag_prev_sibling`, `::test_tag_descendants`

### FR-WASM-014: Ancestors and closest
WHEN `parents` / `ancestors` are read THE SYSTEM SHALL return ancestors nearest first; `closest(selector)` SHALL return the nearest matching ancestor excluding self or `undefined`, and throw on invalid selectors.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/web.rs::test_tag_parents`, `::test_tag_ancestors`, `::test_tag_parents_empty_for_root`, `::test_tag_closest*` (5 tests)

### FR-WASM-015: Sibling collections
WHEN `nextSiblings`, `prevSiblings`, `siblings` are read THE SYSTEM SHALL return following (document order), preceding (reverse order) and all-except-self siblings, elements only.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/web.rs::test_tag_next_siblings*`, `::test_tag_prev_siblings*`, `::test_tag_siblings*`

### FR-WASM-016: Scoped queries and child count
WHEN `find`, `findAll`, `select` are called on `Tag` THE SYSTEM SHALL search descendants only; `length` SHALL return the child element count.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/web.rs::test_tag_scoped_find`, `::test_tag_scoped_find_all`, `::test_tag_length`

### FR-WASM-017: textNodes and filtered children
WHEN `textNodes` (getter) is read THE SYSTEM SHALL return descendant text in document order; `childrenByName` SHALL ignore ASCII case; `childrenByClass` SHALL return direct children with the class.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/acceptance.rs::test_children_by_name_ignores_ascii_case`, `::test_text_nodes_returns_descendants_in_document_order`, `tests/web.rs::test_text_nodes_*`, `::test_children_by_name_*`, `::test_children_by_class_*`

### FR-WASM-018: parseBatch (sequential)
WHEN `parseBatch(documents: string[], config?: SoupConfig)` is called THE SYSTEM SHALL parse each document sequentially with the config, return `Soup[]` in order, and throw `Error("document <index>: <cause>")` for the first failing document.
**Priority**: must
**Source**: `src/lib.rs` (`parse_batch`)
**Verified by**: `tests/web.rs::test_parse_batch`, `::test_parse_batch_empty`. Error index naming: none found.

### FR-WASM-019: version()
WHEN `version()` is called THE SYSTEM SHALL return the crate version.
**Priority**: should
**Source**: `src/lib.rs`
**Verified by**: `tests/web.rs::test_version`

### FR-WASM-020: Type declarations
WHEN the package is built THE SYSTEM SHALL ship wasm-bindgen generated `pkg/scrape_wasm.d.ts` (the `types` entry) and CI SHALL assert that the hand-written `js/index.d.ts` declares the same exported classes, functions and `Class.member` names (names only, not types).
**Priority**: must
**Source**: `package.json` (`types`), `scripts/check-dts.mjs`, `.config/mise/config.toml` (`wasm:check-dts`)
**Verified by**: CI job `build-wasm` (chrome) step "Check type declarations"; no local test

### FR-WASM-021: Shared cross-binding cases
WHEN the WASM tests run THE SYSTEM SHALL execute every case in `tests/shared/test_cases.json`.
**Priority**: should
**Source**: `tests/shared.rs`
**Verified by**: `tests/shared.rs` (36 cases, `wasm_bindgen_test`)

### FR-WASM-022: Build profile
WHEN a release build runs THE SYSTEM SHALL build with `wasm-pack build --target web --release` and `wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int`; `scripts/analyze-size.sh` SHALL verify the bundle stays under 1,441,792 bytes.
**Priority**: should
**Source**: `Cargo.toml` (`[package.metadata.wasm-pack.profile.release]`), `package.json`, `scripts/analyze-size.sh`, `.config/mise/config.toml` (`wasm:build`)
**Verified by**: CI `wasm:build`; `analyze-size.sh` is manual (not in CI)

### FR-WASM-023: Package format
WHEN the package is consumed THE SYSTEM SHALL be an ES module (`"type": "module"`) exposing `./pkg/scrape_wasm.js` through the `import` condition only, `./pkg/*` for assets, `sideEffects: ["./pkg/scrape_wasm.js"]`.
**Priority**: must
**Source**: `package.json`
**Verified by**: none found

### FR-WASM-024: Text options
WHEN `getText({ separator?, strip? })` is called on `Soup` or `Tag` THE SYSTEM SHALL return what core `text_with` returns.
**Priority**: must
**Source**: `crates/scrape-wasm/src/options.rs`
**Verified by**: `tests/shared/io_cases.json` runner

### FR-WASM-025: Byte input
WHEN `Soup.fromBytes(uint8Array, { encoding?, fallback? }, config?)` is called THE SYSTEM SHALL decode and parse as core `parse_bytes`; the `encoding` getter SHALL be `{ name, source, hadReplacements }` or `null` for string input.
**Priority**: must
**Source**: `crates/scrape-wasm/src/soup.rs`
**Verified by**: `crates/scrape-wasm/tests/`

### FR-WASM-026: Streaming rewriter
WHEN `new StreamingSoup({ maxMemory?, encoding?, passThroughOnMemoryLimit? })` is used THE SYSTEM SHALL register `onElement`, `onText`, `onEndTag`, `onDoctype`, `onComment`, `onDocumentEnd` and `onPassThrough` handlers before the first `write`, return rewritten bytes from `write` and `end`, escape inserted content unless `{ html: true }`, and expose the getter `passedThrough`, updated after every write. A thrown value SHALL propagate unchanged and end the stream; a returned promise or thenable raises `TypeError`; late registration, a re-entrant call and use after `end` or a failure throw with the `StreamSlot` messages (FR-STRM-029), and an element, comment or document-end object used after its callback throws; `onEndTag` passes a `StreamingEndTag` (`tagName()`, `before`, `after`) and `onPassThrough` a `StreamingPassThrough` (`append`), with the limits of FR-STRM-035 in the declarations, which throw `the end tag can only be used inside its handler` and `the pass-through can only be used inside its handler` afterwards. A stream dropped without `end()` SHALL be collectable with its handlers.
**Priority**: must
**Source**: `crates/scrape-wasm/src/streaming.rs`
**Verified by**: `crates/scrape-wasm/tests/streaming.test.mjs`, `gc.test.mjs`, `accept_447.test.mjs`, `accept_458.test.mjs`, `accept_458_holdout.test.mjs`

### FR-WASM-027: XML and byte input
THE SYSTEM SHALL provide `Soup.parseXml(xml, config?)`, `Soup.parseFragmentBytes(data, options?, context?, config?)` and `parseBatchBytes(documents, options?, config?)` with the core behaviour; the batch is sequential.
**Priority**: must
**Source**: `crates/scrape-wasm/src/`
**Verified by**: `crates/scrape-wasm/tests/accept_447.test.mjs`

## 4. Non-Functional Requirements

### NFR-PERF-WASM-001: Size budget
The release bundle SHALL stay under 1,441,792 bytes (1408 KiB; 1,356,797 bytes measured) (checked by `scripts/analyze-size.sh`; README quotes 285 KB minified+gzip, `docs/src/getting-started/installation.md` quotes ~400 KB / ~120 KB gzip).

### NFR-PERF-WASM-002: Single-threaded
The module SHALL not use threads or `parallel`; batch parsing is sequential.

### NFR-POR-WASM-001: Runtimes
Browsers (Chrome and Firefox tested in CI; Safari excluded as WebDriver is unreliable), Deno and edge runtimes. Node >= 22 for tooling.

### NFR-REL-WASM-001: Single-threaded sharing
`Soup` and `Tag` use `Rc<CoreSoup>` and are not `Send`; they SHALL not cross Web Workers.

### NFR-REL-WASM-002: Panic diagnostics
Panics SHALL surface via `console_error_panic_hook` by default.

### NFR-USE-WASM-001: TypeScript
Declarations SHALL accompany the package (FR-WASM-020).

### NFR-SEC-WASM-001: No unsafe; bounded depth
`unsafe_code = "deny"`; `max_depth` guards the (small) WASM stack. npm publish uses provenance.

### NFR-MNT-WASM-001: Lint
`biome check js/ scripts/` SHALL pass (`mise run wasm:lint`).

## 5. Data Model

| JS type | Rust | Notes |
|---|---|---|
| `Soup` | `struct Soup { inner: Rc<CoreSoup> }` | `free()` generated by wasm-bindgen |
| `Tag` | `struct Tag { soup: Rc<CoreSoup>, id: NodeId }` | |
| `CompiledSelector` | `struct { inner: CoreCompiledSelector }` | |
| `SoupConfig` | `struct { max_depth: u32, strict_mode, preserve_whitespace, include_comments, max_attributes: u32, max_extra_nodes: u32 }` | wasm-bindgen class; read through its getters, never consumed |
| `attrs` | `js_sys::Object` | plain object |

## 6. Edge Cases and Error Handling

| Case | Behavior | Source |
|---|---|---|
| Invalid selector | `Error` with core text | `soup.rs`, `tag.rs` |
| Missing attribute | `undefined` | `tag.rs`, `soup.rs` |
| Reusing a `SoupConfig` | allowed; a freed config throws | `config.rs` (`SoupConfig::core_from_arg`) |
| Calling API before `await init()` | wasm-bindgen runtime error | loader |
| `.wasm` without bulk-memory or nontrapping-float-to-int support | module fails to instantiate | `Cargo.toml` wasm-opt flags |
| Document node count above `u32::MAX` | `length` saturates | `soup.rs` |
| Non-array `documents` or non-string item | `TypeError` (`tests/arguments.test.mjs`) | `lib.rs` |

## 7. Success Criteria

- SC-WASM-001: `mise run wasm:test` passes on Chrome and Firefox.
- SC-WASM-002: `mise run wasm:check-dts` reports identical exported names.
- SC-WASM-003: `mise run wasm:lint` passes.
- SC-WASM-004: release bundle below 1,441,792 bytes.

## 8. Agent Boundaries

- **Always**: keep `js/index.d.ts` in step with exported Rust items (CI checks names); keep parity with [[../bindings-python/parity-matrix]]; update `CHANGELOG.md`.
- **Ask first**: enabling `parallel`, changing wasm-opt feature flags (browser support), changing the package format (adding a CommonJS or bundler target).
- **Never**: add threading assumptions, `unsafe`, filesystem APIs, or `getrandom`-style dependencies that bloat the bundle.

## 9. Open Questions

> [!question] Hand-written `js/index.d.ts` is not published
> `package.json` `types` points to generated `pkg/scrape_wasm.d.ts`; `js/index.d.ts` only participates in `check-dts.mjs`, which compares names, not signatures. Types differ (`attrs: Record<string,string>` hand-written vs `any`/`object` generated).

> [!question] Browser support claims vs build flags
> README lists Chrome 80+, Firefox 75+, Safari 13+, `installation.md` lists Chrome 57+, Firefox 52+, Safari 11+ and Edge 16+. The release build enables `--enable-bulk-memory` and `--enable-nontrapping-float-to-int`, which older engines (e.g. Safari before 15, Firefox before 79) do not accept, so both tables are likely wrong. Safari is not tested in CI.

> [!question] Installation doc path is wrong
> `docs/src/getting-started/installation.md` imports `./node_modules/@fast-scrape/wasm/scrape_wasm.js`; the package exposes `./pkg/scrape_wasm.js`.

> [!question] Only an ESM `web` target is published
> `package.json` defines scripts for `bundler` and `nodejs` targets, but the release workflow builds `--target web` and `exports` has an `import` condition only (no `require`/`default`). Node CommonJS consumers cannot `require` the package. Claims like "Deno and Cloudflare Workers" keywords are untested.

> [!question] `attrs` swallows errors
> `let _ = js_sys::Reflect::set(...)` ignores failures silently.

> [!question] Misnamed test
> `tests/web.rs::test_children_by_name_case_normalized` exercises parser lowercasing, not the ASCII-case-insensitive argument (covered only in `acceptance.rs`).

> [!question] Documentation claims
> README says "1.5-2x faster than DOMParser" and "Native-comparable"; no benchmark in the repo reproduces it. `docs/src/README.md` claims "Identical API".

## 10. See Also

- [[plan]], [[tasks]], [[../bindings-python/parity-matrix]]
- [[../bindings-python/spec]], [[../bindings-node/spec]]
- [[../query/spec]], [[../parser/spec]], [[../dom/spec]]
- `crates/scrape-wasm/README.md`
