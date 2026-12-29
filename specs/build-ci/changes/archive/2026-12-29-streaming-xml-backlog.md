---
tags: [sdd, delta, build-ci]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# build-ci: streaming-xml-backlog

## ADDED

### FR-CI-038: CLI without the url feature
WHEN the Ubuntu test job or `mise run ci` runs THE SYSTEM SHALL run `mise run test:cli-minimal`: clippy and nextest for `scrape-cli` with `--no-default-features`.
**Priority**: must
**Source**: `.config/mise/config.toml`, `.github/workflows/ci.yml`
**Verified by**: the task itself

## MODIFIED

### FR-CI-025: Dependency policy

**Old**: WHEN `cargo deny check` runs THE policy SHALL evaluate all features against seven targets (linux gnu/musl x86_64, linux aarch64, macOS x86_64/aarch64, windows msvc, wasm32), allow only MIT, Apache-2.0 (and LLVM-exception), BSD-3-Clause, ISC, Zlib, MPL-2.0, Unicode-3.0, CDLA-Permissive-2.0 (plus NCSA for `libfuzzer-sys`), deny crates `failure` and `ring` (reason: no post-quantum support), deny unknown registries, warn on unknown git sources and multiple versions, and document each `skip` entry with a reason.

**New**: WHEN `cargo deny check` runs THE policy SHALL evaluate all features against seven targets (linux gnu/musl x86_64, linux aarch64, macOS x86_64/aarch64, windows msvc, wasm32), allow only MIT, Apache-2.0 (and LLVM-exception), BSD-3-Clause, ISC, Zlib, MPL-2.0, Unicode-3.0, CDLA-Permissive-2.0 (plus crate-scoped exceptions: NCSA for `libfuzzer-sys`, BSL-1.0 for `clipboard-win` and `error-code`), deny crates `failure` and `ring` (reason: no post-quantum support), deny unknown registries, warn on unknown git sources and multiple versions, and document each `skip` entry with a reason.

### FR-CI-029: Fuzz targets

**Old**: THE repository SHALL provide `fuzz/`, a workspace of its own that builds `scrape-core` with `full`, with targets for parsing, fragment parsing, streaming, parse-serialize-parse, selector strings and compiled selectors, seeds in `fuzz/seeds/<target>/` and a committed `Cargo.lock`. `mise run fuzz` SHALL run every target for `FUZZ_SECONDS` (default 30) with `-timeout` and `-rss_limit_mb`; CI SHALL run it on Rust changes, and the `Scheduled` workflow SHALL run it weekly for 600 seconds per target. With `CI` set the fuzzer output SHALL be withheld, only the failing target named, and no input uploaded.

**New**: THE repository SHALL provide `fuzz/`, a workspace of its own that builds `scrape-core` with `full`, with targets for parsing (HTML, and XML in both modes), fragment parsing, streaming, parse-serialize-parse, selector strings and compiled selectors, seeds in `fuzz/seeds/<target>/` and a committed `Cargo.lock`. `mise run fuzz` SHALL run every target for `FUZZ_SECONDS` (default 30) with `-timeout` and `-rss_limit_mb`; CI SHALL run it on Rust changes, and the `Scheduled` workflow SHALL run it weekly for 600 seconds per target. With `CI` set the fuzzer output SHALL be withheld, only the failing target named, and no input uploaded.

### FR-CI-030: Benchmarks

**Old**: WHEN `cargo bench -p scrape-core` runs THE workspace SHALL provide criterion benches including `parse`, `selector_optimization` (with a `selectors/has` group), `fragment_and_extraction` and `performance`; there is no `simd` bench.

**New**: WHEN `cargo bench -p scrape-core` runs THE workspace SHALL provide criterion benches including `parse`, `selector_optimization` (with a `selectors/has` group), `fragment_and_extraction`, `performance` and `streaming` (with a `streaming_value_selectors` group); there is no `simd` bench. The comparison benchmark SHALL assert that every benchmarked selector has a match in its fixture.
