---
tags: [sdd, plan, bindings-node]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[tasks]]", "[[../bindings-python/parity-matrix]]", "[[../bindings-python/plan]]", "[[../bindings-wasm/plan]]", "[[../product/SRS]]"]
---

# Plan: Node.js bindings (`scrape-node`)

## Architecture

```mermaid
flowchart LR
    App[Node.js / TypeScript app] --> Loader["index.js (generated loader)"]
    Loader -->|optionalDependencies| Plat["@fast-scrape/node-<platform> .node binary"]
    Loader -.types.-> Dts[index.d.ts]
    Plat --> Addon
    subgraph scrape-node cdylib
        Addon[lib.rs: version] --> Soup[soup.rs]
        Addon --> Tag[tag.rs]
        Addon --> Sel[selector.rs]
        Addon --> Cfg[config.rs]
        Addon --> Batch[batch.rs]
        Soup --> Err[error.rs IntoNapiError]
        Tag --> Err
    end
    Soup --> Core[scrape_core::Soup]
    Batch --> Par[scrape_core::parallel]
```

Depends only on `scrape-core` (`parallel`, `streaming`, `encoding`), `napi` (feature `napi9`), `napi-derive`, `napi-build`.

## Key Design Decisions

| Decision | What the code does | Why | Source |
|---|---|---|---|
| Config as plain object | `#[napi(object)] SoupConfig` with `Option` fields | idiomatic JS options bag; TS interface generated | `src/config.rs` |
| Generated loader and types | `napi build --platform` writes `index.js` and `index.d.ts`, committed | consumers need no build; CI diffs them | `package.json`, `ci.yml` |
| Per-platform packages | six `npm/*/package.json` plus `optionalDependencies` | avoids install-time compilation | `npm/`, `package.json` |
| Arc-shared document | `Soup` and `Tag` share `Arc<CoreSoup>` | tags outlive local variables; `Send` | `src/tag.rs` |
| Eager arrays | navigation returns `Vec<Tag>` | no lifetime coupling to Rust iterators | `src/tag.rs` |
| Getter vs method | pure reads (`parents`, `textNodes`, `length`) are getters; `closest`, `findAll` are methods | JS convention; differs from Python for `text_nodes` | `src/tag.rs` |
| Aliases | `select` = `findAll`; `attr` = `get`; `ancestors` = `parents` | ergonomics (cheerio style) | `src/soup.rs`, `src/tag.rs` |
| Error statuses | selector and parse errors `InvalidArg`; I/O `GenericFailure` | napi error codes | `src/error.rs` |
| Test runner | `scripts/run-tests.mjs` using `node:test` `run()` with own glob | Windows cmd quoting; guards against zero tests | `scripts/run-tests.mjs` |
| Package verification | `verify-package.sh` packs main + platform tarball and installs offline | proves published artifact loads | `scripts/verify-package.sh` |

## Project Structure

```
crates/scrape-node/
  Cargo.toml build.rs package.json biome.json pnpm-workspace.yaml
  index.js index.d.ts                    generated, committed
  npm/{darwin-arm64,darwin-x64,linux-arm64-gnu,linux-x64-gnu,linux-x64-musl,win32-x64-msvc}/package.json
  scripts/run-tests.mjs verify-package.sh
  src/lib.rs batch.rs config.rs error.rs selector.rs soup.rs tag.rs
  tests/acceptance.test.js basic.test.js batch.test.js fragment_and_extraction.test.js
        navigation.test.js selectors.test.js shared.test.js soup.test.js tag.test.js
```

## API Design

Exports: classes `Soup`, `Tag`, `CompiledSelector`; interface `SoupConfig`; functions `parseBatch`, `version`; constant `__napiBindingTarget`. Full member list in [[spec#3 Functional Requirements]] and [[../bindings-python/parity-matrix]].

## Testing Strategy

| File | Focus |
|---|---|
| `soup.test.js` | parsing, properties, find, errors, fromFile, version |
| `tag.test.js` | content, attributes, length |
| `selectors.test.js` | selector syntax coverage |
| `navigation.test.js` | parent/children/siblings/closest/parents |
| `fragment_and_extraction.test.js` | fragments, compiled selectors, extraction, textNodes, filters |
| `batch.test.js` | order, config, empty, 1000 docs |
| `acceptance.test.js` | #271 / #275 parity |
| `shared.test.js` | `tests/shared/test_cases.json` |
| `basic.test.js` | binary exists |
| Release | `verify-package.sh` |

Gaps: config flag effect, `maxDepth` bounds, wrapper identity behavior, Node 20.

## Performance

`parseBatch` parallelizes in Rust; single-document calls run synchronously on the JS thread (blocking). Per-element getter calls allocate wrapper objects and (for arrays) one napi object per element. No Node benchmarks are in the crate.

## Security

- `unsafe_code = "deny"`; the napi macros generate the FFI glue.
- `max_depth` default 512 prevents stack overflow on hostile input.
- Release uses npm provenance; `index.js` loads only the platform package or `NAPI_RS_NATIVE_LIBRARY_PATH`.
- No cryptography in the crate (PQC n/a).

## Constitution Compliance

| Rule | Status |
|---|---|
| `unsafe_code` deny | compliant |
| no `unwrap`/`expect` | compliant in `src/` |
| `missing_docs` warn | doc comments on all napi items |
| `#[expect(..., reason)]` only | `needless_pass_by_value` and `use_self` carry reasons |
| `#![deny(clippy::all)]` in lib.rs | present (redundant with workspace lints) |

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| `index.d.ts` nullable typing (`undefined | null`) | misleading types | tune napi output or document |
| Node 20 untested | declared support unverified | add to CI matrix or raise `engines` |
| Config only partially tested | silent regression | add behavior tests |
| Missing platform (e.g. linux arm64 musl) | install without binary | documented platform list |

## Contracts

| Symbol | Preconditions | Postconditions | Undefined / unspecified |
|---|---|---|---|
| `new Soup(html, config?)` | `html` string | immutable document | throws `Error` on strict violation or depth overflow; non-string -> napi type error |
| `Soup.fromFile(path, config?)` | readable UTF-8 file | as constructor | throws `GenericFailure` on I/O error; invalid UTF-8 reported as I/O error |
| `Soup.parseFragment(html, context?, config?)` | context valid element name or null/undefined | wrapper-free fragment | unknown context core-defined |
| `find/findAll/select` | valid selector | document order | throws `InvalidArg` |
| `selectText/selectAttr` | valid selector | one entry per match | `null` for missing attribute |
| `Tag` getters | live tag | snapshot arrays, element-only | arrays are copies; mutate freely |
| `Tag.closest` | valid selector | nearest ancestor excluding self | throws on invalid selector |
| `CompiledSelector.compile` | string | reusable selector | throws on invalid syntax |
| `parseBatch(docs, config?)` | array of strings | order preserved, rayon parallel | first failing index named; blocks event loop |
| `SoupConfig` | numbers in `u32` range | defaults for absent fields | out-of-range number: napi conversion error |
| `version()` | none | crate semver string | none |
