---
tags: [sdd, plan, bindings-wasm]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[tasks]]", "[[../bindings-python/parity-matrix]]", "[[../bindings-python/plan]]", "[[../bindings-node/plan]]", "[[../product/SRS]]"]
---

# Plan: WebAssembly bindings (`scrape-wasm`)

## Architecture

```mermaid
flowchart LR
    App[Browser / Deno / Edge JS] --> Glue["pkg/scrape_wasm.js (wasm-bindgen glue, init())"]
    Glue --> Wasm["scrape_wasm_bg.wasm"]
    Glue -.types.-> Dts["pkg/scrape_wasm.d.ts (generated)"]
    Dts -. names checked by check-dts.mjs .- Hand["js/index.d.ts (hand-written)"]
    subgraph scrape-wasm crate cdylib+rlib
        Wasm --> Lib[lib.rs: init, parseBatch, version]
        Lib --> Soup[soup.rs Rc CoreSoup]
        Lib --> Tag[tag.rs]
        Lib --> Sel[selector.rs]
        Lib --> Cfg[config.rs]
    end
    Soup --> Core[scrape_core default features]
```

Dependencies: `scrape-core` (defaults only), `wasm-bindgen`, `js-sys`, optional `console_error_panic_hook`; dev: `wasm-bindgen-test`, `serde`, `serde_json`.

## Key Design Decisions

| Decision | What the code does | Why | Source |
|---|---|---|---|
| `Rc` not `Arc` | `Soup`/`Tag` share `Rc<CoreSoup>` | single-threaded runtime | `src/soup.rs`, `src/tag.rs` |
| Config as class | `#[wasm_bindgen] SoupConfig` with getters/setters | wasm-bindgen cannot take plain option bags without extra glue | `src/config.rs` |
| `undefined` for absence | `Option<T>` maps to `undefined`; `selectAttr` maps missing to `JsValue::UNDEFINED` | wasm-bindgen convention | `src/soup.rs`, `src/tag.rs` |
| Errors via `JsError` | `JsError::new(&e.to_string())` | thrown JS `Error` | all modules |
| No threads | `parseBatch` is a sequential loop, no `parallel` feature | WASM single-threaded; use Workers | `src/lib.rs`, `Cargo.toml` |
| No SIMD | build never enabled SIMD; related API removed in #336 | published builds never had it | `CHANGELOG.md`, `Cargo.toml` |
| Panic hook default | feature `console_error_panic_hook` on by default | readable panics | `Cargo.toml`, `src/lib.rs` |
| Size-optimized release | `wasm-opt -Oz` with bulk-memory and nontrapping-float-to-int | bundle < 500 KB | `Cargo.toml` metadata |
| Web target only | release builds `--target web`; ESM `exports` | browser and edge ESM loading | `package.json`, `release.yml` |
| Declaration drift guard | `check-dts.mjs` compares exported names of generated vs hand-written | cheap parity check | `scripts/check-dts.mjs` |
| crate-type `cdylib` + `rlib` | `rlib` lets tests link the crate natively | integration tests in `tests/*.rs` | `Cargo.toml` |

## Project Structure

```
crates/scrape-wasm/
  Cargo.toml package.json biome.json
  js/index.d.ts                         hand-written declarations (not published)
  scripts/analyze-size.sh check-dts.mjs
  src/lib.rs config.rs selector.rs soup.rs tag.rs
  tests/acceptance.rs shared.rs web.rs   wasm_bindgen_test, run_in_browser
```

## API Design

Exports: classes `Soup`, `Tag`, `CompiledSelector`, `SoupConfig`; functions `parseBatch`, `version`, `init` (start), default `initWasm`. No `fromFile`, no batch config. Member list: [[spec#3 Functional Requirements]], [[../bindings-python/parity-matrix]].

## Testing Strategy

| File | Focus |
|---|---|
| `tests/web.rs` (~110 tests) | config, Soup, Tag, navigation, fragments, compiled selectors, extraction, text nodes, filters, escaping, batch |
| `tests/acceptance.rs` | #271 / #275 parity (strict, depth, children_by_name, text_nodes) |
| `tests/shared.rs` | 36 shared JSON cases |
| CI | headless Chrome and Firefox (`wasm-pack test`), `wasm:check-dts`, `wasm:lint` |

Gaps: `parseBatch` error index, config reuse, `attrs` content, error message text, fragment depth error, Safari.

## Performance

Single-thread parsing in WASM; allocation cost per wrapper. Size controlled by `-Oz`, LTO (`[profile.release]` `lto`, `codegen-units = 1`) at workspace level. README timings are not reproducible from the repo.

## Security

- `unsafe_code = "deny"`; wasm-bindgen glue is generated.
- `max_depth` default 512 protects the limited WASM stack (#321).
- Untrusted HTML never executes: the library only parses and serializes.
- No cryptography (PQC n/a).

## Constitution Compliance

| Rule | Status |
|---|---|
| `unsafe_code` deny | compliant |
| no `unwrap`/`expect` in `src/` | compliant (`let _ =` on `Reflect::set` swallows errors; see open question) |
| `missing_docs` warn | doc comments on exports |
| `#[expect(..., reason)]` only | `needless_pass_by_value` carries a reason |
| Tests may `unwrap` | `tests/web.rs` uses `unwrap` (test code) |

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Config moved on use | confusing runtime error | take by reference or document |
| wasm-opt feature flags vs advertised browsers | module fails on older engines | verify and correct support table |
| Hand-written d.ts drifts in types | misleading docs | compare types, or publish one source |
| ESM-only package | CommonJS consumers blocked | add `default`/`require` export or document |
| Safari untested | silent regressions | manual runs |

## Contracts

| Symbol | Preconditions | Postconditions | Undefined / unspecified |
|---|---|---|---|
| `init()` / `initWasm()` | called once before other exports | glue ready, panic hook set | double init behavior is wasm-bindgen defined |
| `new SoupConfig()` | none | defaults 512/false/false/false | setting `maxDepth` > u32 range wraps via JS number conversion |
| `new Soup(html, config?)` | module initialized | immutable document | throws on strict violation or depth overflow; config handle consumed |
| `Soup.parseFragment(html, context?, config?)` | module initialized | wrapper-free fragment | unknown context core-defined; config consumed |
| `find/findAll/select` | valid selector | document order | throws `Error` on invalid selector |
| `selectText/selectAttr` | valid selector | one entry per match; `undefined` for missing attribute | |
| `Tag` getters | live tag | snapshot arrays, elements only | wrappers must be `free()`d or GC'd; no cross-Worker sharing |
| `CompiledSelector.compile` | string | reusable selector | throws on invalid syntax |
| `parseBatch(docs)` | `string[]` | sequential, order preserved, default config | first failing index in message; blocks the thread |
| `version()` | none | crate semver | |
