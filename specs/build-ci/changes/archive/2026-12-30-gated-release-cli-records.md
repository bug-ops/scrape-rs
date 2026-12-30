---
tags: [sdd, delta, build-ci]
created: 2026-12-30
status: merged
related: ["[[../../spec]]"]
---

# build-ci: gated-release-cli-records

## ADDED

### FR-CI-039: Wheel workflow path filter
WHEN a pull request changes `Cargo.lock`, `crates/scrape-core/**`, `crates/scrape-py/**` or a release or wheel workflow THE `python-wheels` workflow SHALL run.
**Priority**: should
**Source**: `.github/workflows/python-wheels.yml`
**Verified by**: the workflow definition (the root `Cargo.toml` is not in the filter, #495)

## MODIFIED

### FR-CI-002: Path filter definitions

**Old**: WHEN files change THE CI SHALL set `core` for `crates/scrape-core/**`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.cargo/**`, `clippy.toml`, `rustfmt.toml`, `deny.toml`; `rust` for `core` plus `crates/scrape-cli/**`, `tests/**`, `benches/**`, `fuzz/**`; `python`/`node`/`wasm` for their crate directories and `tests/shared/**`; `ci` for `.github/workflows/**`, `.github/actions/**`, `.config/mise/**`, `scripts/**`.

**New**: WHEN files change THE CI SHALL set `core` for `crates/scrape-core/**`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.cargo/**`, `clippy.toml`, `rustfmt.toml`, `deny.toml`; `rust` for `core` plus `crates/scrape-cli/**`, `tests/**`, `benches/**`, `fuzz/**`, `skills/**`, `.claude-plugin/**`; `python`/`node`/`wasm` for their crate directories and `tests/shared/**`; `ci` for `.github/workflows/**`, `.github/actions/**`, `.config/mise/**`, `scripts/**`.

### FR-CI-009: Rust tests, all features

**Old**: WHEN `fmt` and `clippy-all-features` succeeded and `rust` or `ci` changed THE CI SHALL run `cargo nextest run --workspace --all-features` on the three OSes and `cargo build -p scrape-cli --release --all-features`.

**New**: WHEN `fmt` and `clippy-all-features` succeeded and `rust` or `ci` changed THE CI SHALL run `cargo nextest run --workspace --all-features` on the three OSes and `cargo build -p scrape-cli --release --all-features`. The Ubuntu leg SHALL also run the doc tests (`test:doc`) and `cargo package -p scrape-core -p scrape-cli` (task `package`, with `--allow-dirty` so that `mise run ci` works before a commit).

### FR-CI-013: WASM matrix

**Old**: WHEN `fmt` and `clippy` succeeded and `wasm`, `core` or `ci` changed THE CI SHALL build with `wasm-pack build crates/scrape-wasm --target web --release` and run `wasm-pack test --headless` in Chrome and Firefox on ubuntu; Chrome additionally SHALL run biome lint, `wasm:check-dts` (`crates/scrape-wasm/scripts/check-dts.mjs`) and `wasm:test-args` (`node --test` over `crates/scrape-wasm/tests/*.test.mjs`, through the JavaScript glue).

**New**: WHEN `fmt` and `clippy` succeeded and `wasm`, `core` or `ci` changed THE CI SHALL build with `wasm-pack build crates/scrape-wasm --target web --release` and run `wasm-pack test --headless` in Chrome and Firefox on ubuntu; Chrome additionally SHALL run biome lint, `wasm:check-dts` (`crates/scrape-wasm/scripts/check-dts.mjs`) and `wasm:test-args` (`node --test` over `crates/scrape-wasm/tests/*.test.mjs`, through the JavaScript glue).
The Chrome leg SHALL raise a warning annotation, without failing, when the `.wasm` file is larger than 1,441,792 bytes.

### FR-CI-017: Concurrency and least privilege

**Old**: WHEN a new commit is pushed to a ref THE CI SHALL cancel the in-flight run of the same workflow and ref; workflow permissions SHALL be `contents: read`; every job SHALL declare `timeout-minutes`; checkouts SHALL use `persist-credentials: false`.

**New**: WHEN a pull request is updated THE CI SHALL cancel its in-flight run; a push run SHALL never be cancelled or queued behind another, one concurrency group per commit, because a release waits for it (FR-REL-028); workflow permissions SHALL be `contents: read`; every job SHALL declare `timeout-minutes`; checkouts SHALL use `persist-credentials: false`.

### FR-CI-020: Task catalog is the CI contract

**Old**: WHEN CI runs a check THE CI SHALL do so by invoking a mise task whose description starts with `CI job:`; `mise run ci` SHALL run fmt:check, lint:clippy, lint:clippy-all, deny, zizmor, msrv, test:rust, test:rust-all, bench:build, build:cli, py:lint, py:test, node:lint, node:test, wasm:lint, wasm:build, wasm:check-dts, wasm:test, wasm:test-args, fuzz, docs:api, test:doc, docs, docs:links, docs:samples, coverage in that order (sequential because cargo and pnpm installs race).

**New**: WHEN CI runs a check THE CI SHALL do so by invoking a mise task whose description starts with `CI job:`; `mise run ci` SHALL run fmt:check, lint:clippy, lint:clippy-all, deny, zizmor, msrv, test:rust, test:rust-all, bench:build, build:cli, package, py:lint, py:test, node:lint, node:test, wasm:lint, wasm:build, wasm:check-dts, wasm:test, wasm:test-args, fuzz, docs:api, test:doc, docs, docs:links, docs:samples, coverage in that order (sequential because cargo and pnpm installs race).
