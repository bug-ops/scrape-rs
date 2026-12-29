---
tags: [sdd, spec, bindings-node]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[../bindings-python/parity-matrix]]", "[[../bindings-python/spec]]", "[[../bindings-wasm/spec]]", "[[../product/SRS]]"]
---

# Specification: Node.js bindings (`@fast-scrape/node`)

Reverse-engineered from `crates/scrape-node` at workspace version 0.3.0 (napi-rs 3, `napi9`). Cross-binding comparison: [[../bindings-python/parity-matrix]].

## 1. Overview

### Problem
Node.js users need a fast, typed HTML parser with CSS selectors that does not require compiling native code at install time.

### Goal
Expose `scrape-core` through a napi-rs native addon published as `@fast-scrape/node` plus six prebuilt platform packages, with a generated loader (`index.js`) and generated TypeScript declarations (`index.d.ts`).

### Out of Scope
- DOM mutation outside streaming handlers.
- Worker-thread tuning (batch parallelism is internal to Rust).
- Browser use (see [[../bindings-wasm/spec]]).

## 2. User Stories

### US-NODE-001: Parse and query
AS A Node developer I WANT `new Soup(html).find("a[href]")` SO THAT I extract data with CSS selectors.
- GIVEN valid HTML WHEN I call `find` THEN I get a `Tag` or `null`.

### US-NODE-002: Batch parse
AS A pipeline author I WANT `parseBatch(docs, config)` SO THAT many documents are parsed on native threads in one call.
- GIVEN 1000 documents WHEN I call `parseBatch` THEN I get 1000 `Soup` objects in input order.

### US-NODE-003: Typed usage
AS A TypeScript user I WANT bundled declarations SO THAT no `@types` package is needed.
- GIVEN `import { Soup } from '@fast-scrape/node'` WHEN I compile THEN types resolve from `index.d.ts`.

### US-NODE-004: Install without a toolchain
AS A CI maintainer I WANT prebuilt platform packages selected by `optionalDependencies` SO THAT `npm install` needs no compiler.
- GIVEN linux-x64-gnu WHEN I install THEN `@fast-scrape/node-linux-x64-gnu` is loaded.

## 3. Functional Requirements

### FR-NODE-001: Package entry and exports
WHEN the package is required or imported THE SYSTEM SHALL resolve `index.js` (CommonJS loader, `main`), expose `index.d.ts` (`types`) through a single `.` export, and ship only `index.js` and `index.d.ts` in the main tarball.
**Priority**: must
**Source**: `crates/scrape-node/package.json`, `crates/scrape-node/index.js`, `crates/scrape-node/index.d.ts`
**Verified by**: `crates/scrape-node/scripts/verify-package.sh` (requires and imports the packed tarball; run in the release workflow `.github/workflows/release.yml`); `tests/basic.test.js` (native binary exists)

### FR-NODE-002: Platform loader and binary packages
WHEN the loader starts THE SYSTEM SHALL load the native binding for the current platform from the matching optional dependency (darwin-arm64, darwin-x64, linux-arm64-gnu, linux-arm64-musl, linux-x64-gnu, linux-x64-musl, win32-arm64-msvc, win32-x64-msvc); musl addons SHALL be linked against musl.
**Priority**: must
**Source**: `crates/scrape-node/index.js`, `package.json`
**Verified by**: `scripts/verify-package.sh`, `verify-package-alpine.sh` in CI and release

### FR-NODE-003: SoupConfig as options object
WHEN a config object `{ maxDepth?, strictMode?, preserveWhitespace?, includeComments?, maxAttributes?, maxExtraNodes? }` is supplied THE SYSTEM SHALL map absent fields to the defaults (512, false, false, false, 1024, 100000) and convert to the core config; unknown keys are ignored and `maxDepth` is a `u32`.
**Priority**: must
**Source**: `src/config.rs` (`SoupConfig`, `to_core`), `index.d.ts` (`SoupConfig` interface)
**Verified by**: `tests/soup.test.js` ("should parse with config"), `tests/acceptance.test.js`. Effect of `preserveWhitespace`/`includeComments`: none found.

### FR-NODE-004: Soup constructor
WHEN `new Soup(html, config?)` is called THE SYSTEM SHALL parse via `Soup::parse_with_config` and throw an `Error` with status `InvalidArg` and the core message on strict violation or a passed limit (depth, attributes, nodes).
**Priority**: must
**Source**: `src/soup.rs` (`Soup::new`), `src/error.rs` (`impl IntoNapiError for ParseError`)
**Verified by**: `tests/acceptance.test.js` ("throws in strict mode...", "throws when maxDepth is exceeded"), `tests/soup.test.js` (parsing)

### FR-NODE-005: Blank input
WHEN the input is empty or only HTML whitespace THE SYSTEM SHALL return an empty document (also in strict mode).
**Priority**: must
**Source**: core `Soup::parse_with_config`; `src/soup.rs`
**Verified by**: `tests/acceptance.test.js` ("accepts blank input"), `tests/soup.test.js` ("should handle empty HTML")

### FR-NODE-006: fromFile
WHEN `Soup.fromFile(path, config?)` is called THE SYSTEM SHALL read the file as UTF-8 and parse it; an I/O failure throws `Error` with status `GenericFailure` and message `I/O error: ...`.
**Priority**: must
**Source**: `src/soup.rs` (`from_file`), `src/error.rs` (`impl IntoNapiError for std::io::Error`)
**Verified by**: `tests/soup.test.js` ("fromFile": parse, file not found matches `/error/i`)

### FR-NODE-007: parseFragment
WHEN `Soup.parseFragment(html, context?, config?)` is called THE SYSTEM SHALL parse without html/body wrapper in the given context (default `"body"`) and throw on parse errors.
**Priority**: must
**Source**: `src/soup.rs` (`parse_fragment`)
**Verified by**: `tests/fragment_and_extraction.test.js` ("Fragment Parsing", 10 tests), `tests/acceptance.test.js` (maxDepth on fragment)

### FR-NODE-008: Document queries
WHEN `find`, `findAll`, `select` are called on `Soup` THE SYSTEM SHALL return `Tag | null` or `Tag[]` in document order; `select` aliases `findAll`.
**Priority**: must
**Source**: `src/soup.rs`
**Verified by**: `tests/soup.test.js` ("find"), `tests/selectors.test.js`

### FR-NODE-009: Selector error mapping
WHEN a selector is invalid THE SYSTEM SHALL throw `Error` with status `InvalidArg` and the core error text as message (`invalid selector at line L, column C: <reason>`).
**Priority**: must
**Source**: `src/error.rs` (`impl IntoNapiError for QueryError`)
**Verified by**: `tests/soup.test.js` ("errors": `/selector/i`), `tests/selectors.test.js` ("error handling": invalid syntax, empty selector), `tests/fragment_and_extraction.test.js` ("should throw on invalid selector" for compile, selectText, selectAttr)

### FR-NODE-010: CompiledSelector
WHEN `CompiledSelector.compile(selector)` (static factory) is called THE SYSTEM SHALL return an immutable object with `source` getter, throwing on invalid syntax; `Soup` and `Tag` accept it in `findCompiled` and `selectCompiled`.
**Priority**: must
**Source**: `src/selector.rs`, `src/soup.rs`, `src/tag.rs`
**Verified by**: `tests/fragment_and_extraction.test.js` ("CompiledSelector", "Scoped Extraction Methods")

### FR-NODE-011: Bulk extraction
WHEN `selectText(selector)` / `selectAttr(selector, attr)` are called on `Soup` or `Tag` THE SYSTEM SHALL return `string[]` and `(string | null)[]` (typed `string | undefined | null`), `null` for missing attributes.
**Priority**: must
**Source**: `src/soup.rs`, `src/tag.rs`
**Verified by**: `tests/fragment_and_extraction.test.js` ("Extraction Methods", "Scoped Extraction Methods")

### FR-NODE-012: Soup getters
WHEN `root`, `title`, `text`, `length` are read and `toHtml()` called THE SYSTEM SHALL return `Tag | null`, `string | null`, `string`, node count (`u32`, saturating at `u32::MAX`) and serialized HTML.
**Priority**: must
**Source**: `src/soup.rs`
**Verified by**: `tests/soup.test.js` ("properties")

### FR-NODE-013: Tag content getters
WHEN `name`, `text`, `innerHTML`, `outerHTML` are read THE SYSTEM SHALL return tag name (`string | null`), descendant text and serialized HTML (note uppercase `HTML`).
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/tag.test.js` ("content")

### FR-NODE-014: Attributes and classes
WHEN `get(name)` or `attr(name)` (alias) is called THE SYSTEM SHALL return the value or `null`; `hasAttr`, `hasClass`, `classes`, and `attrs` (plain object copy of the attribute map, key order unspecified) SHALL behave as in core. An attribute named `__proto__` SHALL be an own data property of `attrs` that leaves the prototype unchanged.
**Priority**: must
**Source**: `src/tag.rs` (`get_attr` exported as `attr`, `get`, `has_attr`, `attrs`, `has_class`, `classes`)
**Verified by**: `tests/tag.test.js` ("attributes"), `crates/scrape-node/tests/accept_447.test.js`

### FR-NODE-015: Navigation getters
WHEN `parent`, `children`, `nextSibling`, `prevSibling`, `descendants` are read THE SYSTEM SHALL return elements only (`null` or `[]` when none).
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/navigation.test.js` ("parent", "children", "siblings", "descendants")

### FR-NODE-016: Ancestors and closest
WHEN `parents` / `ancestors` are read THE SYSTEM SHALL return ancestors nearest first; `closest(selector)` SHALL return the nearest matching ancestor excluding self, or `null`.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/navigation.test.js` ("parents and ancestors (Phase 12)", "closest (Phase 12)")

### FR-NODE-017: Sibling collections
WHEN `nextSiblings`, `prevSiblings`, `siblings` are read THE SYSTEM SHALL return following siblings (document order), preceding siblings (reverse order) and all siblings except self, elements only.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/navigation.test.js` ("nextSiblings", "prevSiblings", "siblings")

### FR-NODE-018: Scoped queries and child count
WHEN `find`, `findAll`, `select` are called on `Tag` THE SYSTEM SHALL search descendants only; `length` SHALL return the child element count.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/navigation.test.js` ("scoped queries"), `tests/tag.test.js` ("length")

### FR-NODE-019: textNodes, childrenByName, childrenByClass
WHEN `textNodes` (a getter) is read THE SYSTEM SHALL return descendant text nodes in document order; `childrenByName(name)` SHALL match ignoring ASCII case; `childrenByClass(c)` SHALL match direct children having the class.
**Priority**: must
**Source**: `src/tag.rs`
**Verified by**: `tests/acceptance.test.js` (both), `tests/fragment_and_extraction.test.js` ("Text Nodes", "Filtered Iterators")

### FR-NODE-020: parseBatch
WHEN `parseBatch(documents, config?)` is called THE SYSTEM SHALL parse all documents with `scrape_core::parallel::parse_batch_with_config` (rayon, calling thread blocked), return `Soup[]` in input order, and throw `Error` (status `InvalidArg`) `document <index>: <cause>` for the first failing index.
**Priority**: must
**Source**: `src/batch.rs`
**Verified by**: `tests/batch.test.js` (order, empty, config, 1000-document batch, malformed), `tests/acceptance.test.js` ("parseBatch names the first failing index")

### FR-NODE-021: version()
WHEN `version()` is called THE SYSTEM SHALL return the crate version string.
**Priority**: should
**Source**: `src/lib.rs`
**Verified by**: `tests/soup.test.js` ("version")

### FR-NODE-022: Generated declarations are committed and current
WHEN the addon is rebuilt THE SYSTEM SHALL regenerate `index.js` and `index.d.ts` and CI SHALL fail if the committed copies differ.
**Priority**: must
**Source**: `.github/workflows/ci.yml` job `build-node` (`git diff --exit-code crates/scrape-node/index.js crates/scrape-node/index.d.ts`)
**Verified by**: CI only; no local test

### FR-NODE-023: Shared cross-binding cases
WHEN the Node tests run THE SYSTEM SHALL execute every case in `tests/shared/test_cases.json`.
**Priority**: should
**Source**: `tests/shared.test.js`
**Verified by**: `tests/shared.test.js` ("Shared Test Cases", 36 cases)

### FR-NODE-024: Test runner guards against empty runs
WHEN `pnpm test` runs THE SYSTEM SHALL discover `tests/**/*.test.js`, fail if none match, and fail if no test executed.
**Priority**: should
**Source**: `scripts/run-tests.mjs`
**Verified by**: none (script is the check)

### FR-NODE-025: Text options
WHEN `getText({ separator?, strip? })` is called on `Soup` or `Tag` THE SYSTEM SHALL return what core `text_with` returns.
**Priority**: must
**Source**: `crates/scrape-node/src/text.rs`
**Verified by**: `tests/shared/io_cases.json` runner

### FR-NODE-026: Byte input
WHEN `Soup.fromBytes(buffer, { encoding?, fallback? }, config?)` is called THE SYSTEM SHALL read the options, copy the buffer and parse as core `parse_bytes`; the `encoding` getter SHALL be `{ name, source, hadReplacements }` or `null` for string input.
**Priority**: must
**Source**: `crates/scrape-node/src/encoding.rs`, `soup.rs`
**Verified by**: `crates/scrape-node/tests/from_bytes.test.js`

### FR-NODE-027: Streaming rewriter
WHEN `new StreamingSoup({ maxMemory?, encoding?, passThroughOnMemoryLimit? })` is used THE SYSTEM SHALL register `onElement`, `onText`, `onEndTag`, `onDoctype`, `onComment`, `onDocumentEnd` and `onPassThrough` handlers before the first `write`, return rewritten bytes from `write` and `end`, escape inserted content unless `{ html: true }`, and expose the getter `passedThrough`, updated after every write. A thrown value SHALL propagate unchanged and end the stream; a returned promise or thenable raises `TypeError`; late registration, a re-entrant call and use after `end` or a failure throw with the `StreamSlot` messages (FR-STRM-029), and an element, comment or document-end object used after its callback throws; `onEndTag` passes a `StreamingEndTag` (`tagName()`, `before`, `after`) and `onPassThrough` a `StreamingPassThrough` (`append`), with the limits of FR-STRM-035 in the declarations, which throw `the end tag can only be used inside its handler` and `the pass-through can only be used inside its handler` afterwards. A refused registration SHALL NOT retain the handler. A stream dropped without `end()` SHALL be collectable with its handlers. A rejected selector throws with code `InvalidArg`.
**Priority**: must
**Source**: `crates/scrape-node/src/streaming.rs`
**Verified by**: `crates/scrape-node/tests/` streaming and `streaming_gc.test.js`, `accept_447.test.js`, `accept_458.test.js`, `accept_458_holdout.test.js`

### FR-NODE-028: Asynchronous parsing
WHEN `Soup.parseAsync`, `Soup.fromFileAsync` or `parseBatchAsync` is called (each with an optional `AbortSignal`) THE SYSTEM SHALL resolve to what the synchronous call returns, throw synchronously for wrong argument types, reject for parse and file errors, and reject with the napi abort error when aborted before it runs; a running parse finishes.
**Priority**: must
**Source**: `crates/scrape-node/src/async_parse.rs`
**Verified by**: `crates/scrape-node/tests/` async tests

### FR-NODE-029: XML and byte input
THE SYSTEM SHALL provide `Soup.parseXml(xml, config?)`, `Soup.parseFragmentBytes(data, options?, context?, config?)` and `parseBatchBytes(documents, options?, config?)` with the core behaviour.
**Priority**: must
**Source**: `crates/scrape-node/src/`
**Verified by**: `crates/scrape-node/tests/accept_447.test.js`

### FR-NODE-030: Constructors require new
WHEN `Soup` or `StreamingSoup` is called without `new` THE SYSTEM SHALL throw `TypeError: Class constructor <name> cannot be invoked without 'new'` and create no native object.
**Priority**: must
**Source**: `crates/scrape-node/src/` (`error.rs`)
**Verified by**: `crates/scrape-node/tests/accept_447.test.js`

## 4. Non-Functional Requirements

### NFR-PERF-NODE-001: Native batch parallelism
`parseBatch` SHALL use rayon inside the native call; a 1000-document batch SHALL complete under 10 s (test threshold). Source `src/batch.rs`; verified `tests/batch.test.js`.

### NFR-POR-NODE-001: Platform and runtime matrix
Targets: macOS x64/arm64, Linux x64 glibc/musl, Linux arm64 glibc, Windows x64. `engines.node >= 22`; CI runs Node 22, 24, 26 on Ubuntu and 24 on macOS/Windows.

### NFR-COM-NODE-001: napi level
Built with `napi9`; the loader enforces binding version equality only when `NAPI_RS_ENFORCE_VERSION_CHECK` is set.

### NFR-USE-NODE-001: Bundled types
Declarations SHALL be generated (not hand-written) so they cannot drift from Rust (FR-NODE-022).

### NFR-REL-NODE-001: Shared immutable document
`Soup` is `Arc<CoreSoup>`; `Tag` holds `Arc` + `NodeId`; no interior mutability after parse.

### NFR-SEC-NODE-001: Supply chain
npm publish SHALL use `--provenance`; the release job verifies the tarballs before publish (`verify-package.sh`); `pnpm-workspace.yaml` overrides platform packages to `-` for source builds.

### NFR-MNT-NODE-001: Lint
`biome check .` (`mise run node:lint`) SHALL pass; Rust crate uses `#![deny(clippy::all)]` plus workspace lints.

## 5. Data Model

| JS type | Rust | Notes |
|---|---|---|
| `Soup` | `struct Soup { inner: Arc<CoreSoup> }` (`#[napi]` class) | no public constructor beyond `new Soup(html, config?)` |
| `Tag` | `struct Tag { soup: Arc<CoreSoup>, id: NodeId }` | each getter returns a new wrapper |
| `CompiledSelector` | `struct { inner: CoreCompiledSelector }` | factory `compile` |
| `SoupConfig` | `#[napi(object)]` struct, all `Option` fields | plain JS object, not a class |
| `attrs` | `HashMap<String,String>` -> `Record<string,string>` | |

## 6. Edge Cases and Error Handling

| Case | Behavior | Source |
|---|---|---|
| Invalid selector | `Error` status `InvalidArg` | `error.rs` |
| Missing attribute | `null` (`get`, `attr`, `selectAttr`) | `tag.rs` |
| Missing file | `Error` `GenericFailure` `I/O error: ...` | `error.rs` |
| `maxDepth` not an integer in `0..=u32::MAX` | `Error` `InvalidArg` (`tests/arguments.test.js`) | `config.rs` |
| Non-string document in batch | napi conversion error (`tests/arguments.test.js`) | `batch.rs` |
| `===` between two getter results for same element | false (new wrapper); `equals(other)` is true | `tag.rs` |
| `matches(sel)` / `matchesCompiled(c)` | tests the element against the whole document, `:scope` is the element | `tag.rs` |
| Platform without prebuilt package | loader throws with attempted package list | `index.js` |
| Child count above `u32::MAX` | saturates | `tag.rs`, `soup.rs` |

## 7. Success Criteria

- SC-NODE-001: `mise run node:test` passes on Node 22/24/25 and all three OS.
- SC-NODE-002: `mise run node:lint` (biome) passes.
- SC-NODE-003: committed `index.js`/`index.d.ts` equal regenerated output.
- SC-NODE-004: `verify-package.sh <platform>` succeeds for the release tarballs.

## 8. Agent Boundaries

- **Always**: regenerate and commit `index.js`/`index.d.ts` after changing exported Rust items; keep API aligned with [[../bindings-python/parity-matrix]]; update `CHANGELOG.md`.
- **Ask first**: changing error status codes, renaming exports, changing `engines`, adding/removing a platform target.
- **Never**: hand-edit generated `index.js`/`index.d.ts`; add `unsafe`; publish without `verify-package.sh`.

## 9. Open Questions

> [!question] README references a type that does not exist
> `crates/scrape-node/README.md` (TypeScript section) imports `type SoupOptions`; the generated declarations export `SoupConfig`, not `SoupOptions`.

> [!question] Misnamed tests
> `tests/fragment_and_extraction.test.js` "should be case sensitive for tag names" asserts that `childrenByName("span")` matches both `SPAN` and `span` (HTML is lowercased by the parser); "should skip elements without attribute" asserts a `null` entry is kept. Neither tests the ASCII-case-insensitive argument (only `acceptance.test.js` does).

> [!question] `preserveWhitespace` / `includeComments` untested end to end
> Only construction with `preserveWhitespace: true` is tested (`soup.test.js`), without checking output.

> [!question] Wrapper identity and string forms
> No `Symbol.iterator`, `toString`, equality or `toJSON`; `tag.parent === tag.parent` is false. Not documented.

> [!question] Typing of nullable values
> `selectAttr` is typed `Array<string | undefined | null>` while runtime yields `null`; `Tag.attrs` is typed `Record<string,string>`.

> [!question] Documentation claims
> `docs/src/README.md` says "Identical API for Rust, Python, Node.js, and WASM"; the bindings differ (see [[../bindings-python/parity-matrix]]). Platform README claims "Uses all CPU cores via native threads" for `parseBatch`, which holds only via the global rayon pool (no thread-count control, unlike Python `n_threads`).

> [!question] `index.js` generated size and WASI branches
> `index.js` is 849 lines of generated loader including WASI and `linux-arm64-musl` style branches for targets not in `napi.targets`; packages for those targets are not published (CHANGELOG #321).

## 10. See Also

- [[plan]], [[tasks]], [[../bindings-python/parity-matrix]]
- [[../bindings-python/spec]], [[../bindings-wasm/spec]]
- [[../query/spec]], [[../parser/spec]], [[../parallel/spec]]
- `crates/scrape-node/README.md`
