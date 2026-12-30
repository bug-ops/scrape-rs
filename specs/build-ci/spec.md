---
tags: [sdd, spec, build-ci]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[../release/spec]]", "[[../product/SRS]]"]
---

# Build, CI and Tooling Specification

## 1. Overview

### Problem

scrape-rs is a polyglot workspace (Rust core and CLI, PyO3, napi-rs and wasm-bindgen bindings). Every change must be verified on three operating systems, five Python versions plus free-threaded 3.15t, three Node.js versions and two browsers, with tool versions that are identical on contributor machines and in CI. Nothing here is product behavior; it is the process and tooling contract.

### Goal

Describe, from the actual files, what the pipeline guarantees: `.github/workflows/ci.yml`, `.github/workflows/docs.yml`, `.github/workflows/dependabot-automerge.yml`, `.github/workflows/labeler.yml`, `.github/actions/setup-mise/action.yml`, `.config/mise/*`, `.github/dependabot.yml`, `.github/labeler.yml`, `.github/codecov.yml`, `deny.toml`, `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `.cargo/config.toml`, `fuzz/`, `benches/`, `crates/scrape-core/benches/`, `tests/`, `scripts/`. Release mechanics live in [[../release/spec]].

### Out of Scope

- Publishing, versioning, tagging ([[../release/spec]]).
- Behavior of the library, CLI and bindings (see the other capability specs in `specs/`).
- Content of user-facing documentation, except where it conflicts with code (section 9).

## 2. User Stories

### US-CI-001: Fast, relevant feedback on a pull request
AS A contributor I WANT only the jobs relevant to my change to run SO THAT feedback is quick.
- GIVEN a PR touching only `crates/scrape-py/**`
- WHEN CI starts
- THEN the Python job and its prerequisites (`fmt`, `clippy`) run and the Rust-only jobs (`security`, `msrv`, `test*`, `coverage`) are skipped.

### US-CI-002: One command reproduces CI locally
AS A contributor I WANT `mise run <task>` to run exactly what CI runs SO THAT "green locally" implies "green in CI".
- GIVEN a clone with `mise install` done
- WHEN I run `mise run ci`
- THEN every CI task runs sequentially with the same pinned tools and `RUSTFLAGS="-D warnings"`.

### US-CI-003: A single required status check
AS A maintainer I WANT one `CI Gate` check for branch protection SO THAT skipped conditional jobs never block a merge and failed ones always do.
- GIVEN any CI run
- WHEN a required job result is `failure` or `cancelled`
- THEN `CI Gate` fails; `skipped` and `success` pass.

### US-CI-004: Dependency updates without toil
AS A maintainer I WANT patch/minor Dependabot PRs merged automatically after CI is green SO THAT dependencies stay current.
- GIVEN a Dependabot PR with a semver-patch update
- WHEN all other checks finish with success, skipped or neutral
- THEN `gh pr merge --auto --squash` is enabled.

### US-CI-005: Supply-chain and license policy enforced
AS A maintainer I WANT `cargo deny check` to gate Rust changes SO THAT advisories, forbidden licenses, banned crates and foreign registries are rejected.
- GIVEN a PR that adds a dependency using an unlisted license
- WHEN the `Security` job runs
- THEN it fails.

### US-CI-006: Early warning of breaking API changes
AS A maintainer I WANT a non-blocking semver signal on PRs SO THAT I know when the next release must be a breaking one.
- GIVEN a PR with a semver-incompatible change to `scrape-core`
- WHEN `Semver (release signal)` fails
- THEN a `Release due` warning annotation is emitted and the merge is not blocked.

## 3. Functional Requirements

### FR-CI-001: Change detection
WHEN a workflow run starts on `push` to `main`/`develop` or on any `pull_request` THE CI SHALL run a `changes` job (dorny/paths-filter) that outputs `core`, `rust`, `python`, `node`, `wasm`, `ci` booleans.
**Priority**: must
**Source**: `.github/workflows/ci.yml` (job `changes`)
**Verified by**: none found (exercised by every CI run)

### FR-CI-002: Path filter definitions
WHEN files change THE CI SHALL set `core` for `crates/scrape-core/**`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.cargo/**`, `clippy.toml`, `rustfmt.toml`, `deny.toml`; `rust` for `core` plus `crates/scrape-cli/**`, `tests/**`, `benches/**`, `fuzz/**`, `skills/**`, `.claude-plugin/**`; `python`/`node`/`wasm` for their crate directories and `tests/shared/**`; `ci` for `.github/workflows/**`, `.github/actions/**`, `.config/mise/**`, `scripts/**`.
**Priority**: must
**Source**: `.github/workflows/ci.yml` (filters, YAML anchor `&core`)
**Verified by**: none found; CHANGELOG #333 and #336 record fixes to these filters

### FR-CI-003: Formatting gate
WHEN `rust`, `ci`, `python`, `node` or `wasm` changed THE CI SHALL run `mise run fmt:check` (`cargo +nightly fmt --check`) with the nightly toolchain and `rustfmt` component.
**Priority**: must
**Source**: `ci.yml` job `fmt`; `.config/mise/config.toml` task `fmt:check`; `rustfmt.toml`
**Verified by**: none found

### FR-CI-004: Clippy with default features
WHEN `rust`, `ci`, `python`, `node` or `wasm` changed THE CI SHALL run `cargo clippy --workspace --all-targets -- -D warnings` with `RUSTFLAGS="-D warnings"` on stable.
**Priority**: must
**Source**: `ci.yml` job `clippy`; task `lint:clippy`
**Verified by**: none found

### FR-CI-005: Clippy with all features and rustdoc gate
WHEN `rust` or `ci` changed THE CI SHALL run clippy with `--all-features` and then `cargo doc --no-deps --all-features --workspace` with `RUSTDOCFLAGS="--deny rustdoc::broken_intra_doc_links -D warnings"`.
**Priority**: must
**Source**: `ci.yml` job `clippy-all-features`; tasks `lint:clippy-all`, `docs:api`
**Verified by**: none found

### FR-CI-006: Dependency audit
WHEN `rust` or `ci` changed THE CI SHALL run `cargo deny check` for the workspace and for `fuzz/` with only `cargo-deny` installed.
**Priority**: must
**Source**: `ci.yml` job `security`; task `deny`; `deny.toml`
**Verified by**: none found

### FR-CI-007: MSRV verification
WHEN `rust` or `ci` changed THE CI SHALL read the first `rust-version` line of `Cargo.toml`, install exactly that toolchain and run `cargo check --workspace --all-targets` with and without `--all-features`.
**Priority**: must
**Source**: `ci.yml` job `msrv`; task `msrv` (RUSTUP_TOOLCHAIN derived by template from `Cargo.toml`); `Cargo.toml` (`rust-version = "1.100"`)
**Verified by**: none found

### FR-CI-008: Rust tests, default features
WHEN `fmt` and `clippy` succeeded and `rust` or `ci` changed THE CI SHALL run `cargo nextest run --workspace` on ubuntu, macos and windows (fail-fast off) and, on ubuntu only, `cargo build --release --benches --workspace`.
**Priority**: must
**Source**: `ci.yml` job `test`; tasks `test:rust`, `bench:build`
**Verified by**: none found

### FR-CI-009: Rust tests, all features
WHEN `fmt` and `clippy-all-features` succeeded and `rust` or `ci` changed THE CI SHALL run `cargo nextest run --workspace --all-features` on the three OSes and `cargo build -p scrape-cli --release --all-features`. The Ubuntu leg SHALL also run the doc tests (`test:doc`) and `cargo package -p scrape-core -p scrape-cli` (task `package`, with `--allow-dirty` so that `mise run ci` works before a commit).
**Priority**: must
**Source**: `ci.yml` job `test-all-features`; tasks `test:rust-all`, `build:cli`
**Verified by**: none found

### FR-CI-010: Python matrix
WHEN `fmt` and `clippy` succeeded and `python`, `core` or `ci` changed THE CI SHALL lint (`ruff check`, `ruff format --check`) and build-and-test with `pytest` on ubuntu Python 3.11, 3.12, 3.13, 3.14, 3.15, 3.15t and on macos and windows with 3.12.
**Priority**: must
**Source**: `ci.yml` job `build-python`; tasks `py:lint`, `py:build`, `py:test`; `.config/mise/config.py3*.toml` (selected through `MISE_ENV`)
**Verified by**: none found

### FR-CI-011: Free-threaded Python leg
WHEN the matrix leg is `3.15t` THE CI SHALL install the interpreter with `actions/setup-python` (mise cannot provide it), install only `uv` via mise and set `UV_PYTHON=3.15t` through `config.py315t.toml`.
**Priority**: should
**Source**: `ci.yml` (step "actions/setup-python" with `if: matrix.python-version == '3.15t'`); `.config/mise/config.py315t.toml`
**Verified by**: none found

### FR-CI-012: Node.js matrix and generated-file drift check
WHEN `fmt` and `clippy` succeeded and `node`, `core` or `ci` changed THE CI SHALL run `biome check`, build the native addon and run tests on ubuntu Node 22, 24, 26 and on macos and windows Node 24, and on ubuntu SHALL fail if `git diff --exit-code crates/scrape-node/index.js crates/scrape-node/index.d.ts` is non-empty after the build.
**Priority**: must
**Source**: `ci.yml` job `build-node`; tasks `node:lint`, `node:build`, `node:test`; `.config/mise/config.node22.toml`, `config.node26.toml`
**Verified by**: none found

### FR-CI-013: WASM matrix
WHEN `fmt` and `clippy` succeeded and `wasm`, `core` or `ci` changed THE CI SHALL build with `wasm-pack build crates/scrape-wasm --target web --release` and run `wasm-pack test --headless` in Chrome and Firefox on ubuntu; Chrome additionally SHALL run biome lint, `wasm:check-dts` (`crates/scrape-wasm/scripts/check-dts.mjs`) and `wasm:test-args` (`node --test` over `crates/scrape-wasm/tests/*.test.mjs`, through the JavaScript glue).
The Chrome leg SHALL raise a warning annotation, without failing, when the `.wasm` file is larger than 1,441,792 bytes.
**Priority**: must
**Source**: `ci.yml` job `build-wasm`; tasks `wasm:lint`, `wasm:build`, `wasm:check-dts`, `wasm:test` (`BROWSER` env, default firefox), `wasm:test-args`
**Verified by**: none found

### FR-CI-014: Coverage upload
WHEN `rust` or `ci` changed and `fmt` and `clippy-all-features` succeeded THE CI SHALL run `cargo llvm-cov --workspace --all-features --lcov --output-path lcov.info` and upload to Codecov with flag `rust`, never failing the job on upload errors (`fail_ci_if_error: false`).
**Priority**: should
**Source**: `ci.yml` job `coverage`; task `coverage`; `.github/codecov.yml`
**Verified by**: none found

### FR-CI-015: Non-blocking semver check
WHEN a `pull_request` event occurs THE CI SHALL run `cargo semver-checks -p scrape-core --all-features` against the latest crates.io release, SHALL emit a `::warning title=Release due` and a step-summary line on failure, and SHALL NOT include the job in `ci-gate.needs`.
**Priority**: should
**Source**: `ci.yml` job `semver`; task `semver`
**Verified by**: none found

### FR-CI-016: Aggregate gate
WHEN CI finishes (`if: always()`) THE CI SHALL fail `CI Gate` if `changes` did not succeed or if any of `fmt, clippy, clippy-all-features, security, workflows, msrv, test, test-all-features, build-python, build-node, build-wasm, coverage, fuzz` is `failure` or `cancelled`, and SHALL treat `skipped` as passing.
**Priority**: must
**Source**: `ci.yml` job `ci-gate`
**Verified by**: none found

### FR-CI-017: Concurrency and least privilege
WHEN a pull request is updated THE CI SHALL cancel its in-flight run; a push run SHALL never be cancelled or queued behind another, one concurrency group per commit, because a release waits for it (FR-REL-028); workflow permissions SHALL be `contents: read`; every job SHALL declare `timeout-minutes`; checkouts SHALL use `persist-credentials: false`.
**Priority**: must
**Source**: `ci.yml` (`concurrency`, `permissions`, per-job `timeout-minutes`)
**Verified by**: none found

### FR-CI-018: Pinned actions
WHEN a workflow references an action THE CI SHALL pin it to a 40-character commit SHA with a trailing version comment.
**Priority**: must
**Source**: all files under `.github/workflows/` and `.github/actions/setup-mise/action.yml`
**Verified by**: none found (convention; Dependabot `github-actions` ecosystem updates SHAs)

### FR-CI-019: Locked tool installation through mise
WHEN a job needs a non-Rust tool THE CI SHALL install it through the composite action `setup-mise`, which pins the mise version (2026.12.6) with per-OS SHA-256, installs with `--locked` and only the tools named in `install_args`, and sets `MISE_SAFE=1`.
**Priority**: must
**Source**: `.github/actions/setup-mise/action.yml`; `.config/mise/config.toml` (`[settings] lockfile = true`, `lockfile_platforms`); `.config/mise/mise*.lock`
**Verified by**: none found

### FR-CI-020: Task catalog is the CI contract
WHEN CI runs a check THE CI SHALL do so by invoking a mise task whose description starts with `CI job:`; `mise run ci` SHALL run fmt:check, lint:clippy, lint:clippy-all, deny, zizmor, msrv, test:rust, test:rust-all, bench:build, build:cli, package, py:lint, py:test, node:lint, node:test, wasm:lint, wasm:build, wasm:check-dts, wasm:test, wasm:test-args, fuzz, docs:api, test:doc, docs, docs:links, docs:samples, coverage in that order (sequential because cargo and pnpm installs race).
**Priority**: must
**Source**: `.config/mise/config.toml` task `ci`
**Verified by**: none found

### FR-CI-021: Per-environment tool overrides
WHEN `MISE_ENV` is `py311|py313|py314|py315|py315t|node22|node26` THE tooling SHALL override only the interpreter (`python`/`UV_PYTHON`) or `node` pin, with one lock file per environment except `py315t` (no pinned tools).
**Priority**: should
**Source**: `.config/mise/config.*.toml`, `.config/mise/mise.*.lock`
**Verified by**: none found

### FR-CI-022: Dependabot schedule
WHEN Monday arrives THE Dependabot config SHALL open update PRs weekly for cargo (`/` and `/fuzz`, group `rust-minor`, limit 5), uv (`/crates/scrape-py`), npm (`/crates/scrape-node`, `/crates/scrape-wasm`) and github-actions (`/` and `/.github/actions/*`), each with commit prefix `deps(<eco>)`, labels and a seven-day cooldown.
**Priority**: should
**Source**: `.github/dependabot.yml`
**Verified by**: none found

### FR-CI-023: Dependabot auto-merge
WHEN a PR author is `dependabot[bot]` THE workflow SHALL, for semver-patch/minor updates of every ecosystem except `github_actions`, wait for all other checks (ignoring `Semver (release signal)`) and enable squash auto-merge, and for semver-major SHALL only add label `major-update`.
**Priority**: should
**Source**: `.github/workflows/dependabot-automerge.yml`
**Verified by**: none found

### FR-CI-024: PR labeler
WHEN a PR is opened, synchronized or reopened THE labeler SHALL add `rust`, `python`, `node`, `wasm`, `ci`, `documentation`, `dependencies` by changed-file globs.
**Priority**: could
**Source**: `.github/workflows/labeler.yml`, `.github/labeler.yml`
**Verified by**: none found

### FR-CI-025: Dependency policy
WHEN `cargo deny check` runs THE policy SHALL evaluate all features against seven targets (linux gnu/musl x86_64, linux aarch64, macOS x86_64/aarch64, windows msvc, wasm32), allow only MIT, Apache-2.0 (and LLVM-exception), BSD-3-Clause, ISC, Zlib, MPL-2.0, Unicode-3.0, CDLA-Permissive-2.0 (plus crate-scoped exceptions: NCSA for `libfuzzer-sys`, BSL-1.0 for `clipboard-win` and `error-code`), deny crates `failure` and `ring` (reason: no post-quantum support), deny unknown registries, warn on unknown git sources and multiple versions, and document each `skip` entry with a reason.
**Priority**: must
**Source**: `deny.toml`
**Verified by**: none found

### FR-CI-026: Compiler and lint baseline
WHEN any crate is built THE workspace SHALL use `rust-toolchain.toml` channel `stable` with `rustfmt` and `clippy`, `.cargo/config.toml` `build.warnings = "deny"`, `rustfmt.toml` (edition 2024, max_width 100, `imports_granularity = "Crate"`), `clippy.toml` (cognitive-complexity 25, unwrap/expect allowed in tests) and the workspace lint table in `Cargo.toml`.
**Priority**: must
**Source**: `rust-toolchain.toml`, `.cargo/config.toml`, `rustfmt.toml`, `clippy.toml`, `Cargo.toml` (`[workspace.lints]`)
**Verified by**: none found

### FR-CI-027: Documentation workflow
WHEN `main` is pushed or a PR targets `main` THE docs workflow SHALL build rustdoc (`docs:api`), run doc-tests (`test:doc`), build the mdBook from `book/` (`docs`), check the internal links and anchors of the built book (`docs:links`), compile and run its Rust samples (`docs:samples`), merge `book/build` with rustdoc under `public/api`, upload a Pages artifact, and deploy only when `github.ref == refs/heads/main`. Runs are cancelled per ref by newer ones; only the deploy job uses the `pages` concurrency group.
**Priority**: should
**Source**: `.github/workflows/docs.yml`; `.config/mise/config.toml`; `book/book.toml`, `book/scripts/`
**Verified by**: none found

### FR-CI-028: Codecov configuration
WHEN Codecov processes a report THE configuration SHALL require CI to pass, use `target: auto` with 1 percent threshold for project and patch, and define flags and components for core, python, node, wasm.
**Priority**: could
**Source**: `.github/codecov.yml`
**Verified by**: none found

### FR-CI-029: Fuzz targets
THE repository SHALL provide `fuzz/`, a workspace of its own that builds `scrape-core` with `full`, with targets for parsing (HTML, and XML in both modes), fragment parsing, streaming, parse-serialize-parse, selector strings and compiled selectors, seeds in `fuzz/seeds/<target>/` and a committed `Cargo.lock`. `mise run fuzz` SHALL run every target for `FUZZ_SECONDS` (default 30) with `-timeout` and `-rss_limit_mb`; CI SHALL run it on Rust changes, and the `Scheduled` workflow SHALL run it weekly for 600 seconds per target. With `CI` set the fuzzer output SHALL be withheld, only the failing target named, and no input uploaded.
**Priority**: could
**Source**: `fuzz/`, `scripts/fuzz.sh`, `.github/workflows/ci.yml` job `fuzz`, `.github/workflows/scheduled.yml`
**Verified by**: the CI job itself

### FR-CI-034: Workflow audit
THE CI SHALL run `zizmor --offline .github/` on every run; an exception SHALL be written with its reason in `.github/zizmor.yml` or next to the line.
**Priority**: should
**Source**: `ci.yml` job `workflows`; task `zizmor`
**Verified by**: the job itself

### FR-CI-035: Tool pin report
WHEN the `Scheduled` workflow runs THE CI SHALL install the locked tools and report `mise outdated --bump` in the job summary with a warning, without failing.
**Priority**: could
**Source**: `scheduled.yml` job `tool-pins`
**Verified by**: none found

### FR-CI-030: Benchmarks
WHEN `cargo bench -p scrape-core` runs THE workspace SHALL provide criterion benches including `parse`, `selector_optimization` (with a `selectors/has` group), `fragment_and_extraction`, `performance` and `streaming` (with a `streaming_value_selectors` group); there is no `simd` bench. The comparison benchmark SHALL assert that every benchmarked selector has a match in its fixture.
**Priority**: should
**Source**: `crates/scrape-core/benches/`
**Verified by**: `ci.yml` step "Check benchmarks compile"

### FR-CI-031: Cross-binding shared test cases
WHEN binding tests run THE repository SHALL provide `tests/shared/test_cases.json`, consumed by `tests/integration/mod.rs`, `crates/scrape-wasm/tests/shared.rs`, `crates/scrape-node/tests/shared.test.js` and `crates/scrape-py/tests/test_shared.py`.
**Priority**: should
**Source**: `tests/shared/test_cases.json`, the four consumers
**Verified by**: the four consumer test files

### FR-CI-032: Line-ending normalization
WHEN a Windows checkout has `core.autocrlf=true` THE repository SHALL force LF on Node/WASM JS, MJS, TS and JSON files so biome passes.
**Priority**: could
**Source**: `.gitattributes`
**Verified by**: none found

### FR-CI-033: Contribution templates
WHEN a PR or issue is opened THE repository SHALL offer `.github/PULL_REQUEST_TEMPLATE.md` and bug/feature issue forms (blank issues disabled).
**Priority**: could
**Source**: `.github/PULL_REQUEST_TEMPLATE.md`, `.github/ISSUE_TEMPLATE/*`
**Verified by**: none found

### FR-CI-036: Node platform build job
WHEN the Node path filter matches THE CI SHALL build and load the addon for linux-x64-musl, linux-arm64-musl and win32-arm64-msvc in `build-node-platforms`, which `CI Gate` requires.
**Priority**: must
**Source**: `.github/workflows/ci.yml`
**Verified by**: `ci.yml`

### FR-CI-037: Shared input and output cases
WHEN binding or CLI tests run THE repository SHALL provide `tests/shared/io_cases.json` (and `io_cases_holdout.json`) for text options and byte input, read by one runner per interface.
**Priority**: must
**Source**: `tests/shared/`
**Verified by**: the five runners

### FR-CI-038: CLI without the url feature
WHEN the Ubuntu test job or `mise run ci` runs THE SYSTEM SHALL run `mise run test:cli-minimal`: clippy and nextest for `scrape-cli` with `--no-default-features`.
**Priority**: must
**Source**: `.config/mise/config.toml`, `.github/workflows/ci.yml`
**Verified by**: the task itself

### FR-CI-039: Wheel workflow path filter
WHEN a pull request changes `Cargo.lock`, `crates/scrape-core/**`, `crates/scrape-py/**` or a release or wheel workflow THE `python-wheels` workflow SHALL run.
**Priority**: should
**Source**: `.github/workflows/python-wheels.yml`
**Verified by**: the workflow definition (the root `Cargo.toml` is not in the filter, #495)

## 4. Non-Functional Requirements

### NFR-SEC-CI-001: Third-party actions are immutable
Every `uses:` is SHA-pinned (FR-CI-018). Source: all workflow files.

### NFR-SEC-CI-002: Minimal token permissions
Workflow default `contents: read`; write scopes only per job (`pages`, `pull-requests`, `contents` for auto-merge). Source: `ci.yml`, `docs.yml`, `dependabot-automerge.yml`, `labeler.yml`.

### NFR-SEC-CI-003: Bootstrap binary is checksum-verified
mise is downloaded with a pinned SHA-256 per OS. Source: `setup-mise/action.yml`.

### NFR-SEC-CI-004: No `ring`
`ring` is a denied crate (no post-quantum support); TLS for the CLI `url` feature goes through `ureq/rustls`. Source: `deny.toml`, `crates/scrape-cli/Cargo.toml`. See open question on `Cargo.lock`.

### NFR-REL-CI-001: Reproducible tool versions
Tools come from lock files (`lockfile = true`, four platforms). Source: `.config/mise/config.toml`.

### NFR-REL-CI-002: Bounded runtime
Job timeouts: 5 to 30 minutes; superseded runs cancelled. Source: `ci.yml`.

### NFR-PERF-CI-001: Cache reuse
`Swatinem/rust-cache` with per-job `shared-key`; docs workflow uses `actions/cache`. `CARGO_INCREMENTAL=0`. Source: `ci.yml`, `docs.yml`.

### NFR-POR-CI-001: Cross-platform test coverage
Rust tests on Linux, macOS, Windows; bindings on Linux with a version matrix and one version on macOS/Windows. WASM tests Linux only. Source: `ci.yml`.

### NFR-MNT-CI-001: Single task interface
CI and contributors use the same mise tasks; descriptions name the CI job they back. Source: `.config/mise/config.toml`, `CONTRIBUTING.md`.

### NFR-COM-CI-001: Warnings are errors
`RUSTFLAGS=-D warnings` in CI env and in tasks, `build.warnings = "deny"`. Source: `ci.yml`, `.cargo/config.toml`.

## 5. Data Model

| Artifact | Location | Role |
|----------|----------|------|
| Job output flags | `changes` job outputs | `core, rust, python, node, wasm, ci` |
| Matrix legs | `ci.yml` `strategy.matrix.include` | `{os, python-version, mise-env}`, `{os, node-version, mise-env}`, `{browser, os, tools}` |
| Tool pins | `.config/mise/config*.toml` | node 24, pnpm 12.31.0, python 3.12, uv 0.14, wasm-pack 0.15.2, mdBook 0.5, cargo-nextest 0.9, cargo-deny 0.22, cargo-llvm-cov 0.9, git-cliff 2, cargo-semver-checks 0.52, zizmor 1.33, zig 0.16.0, cargo-zigbuild 0.25, cargo-fuzz 0.13 |
| Lock files | `.config/mise/mise*.lock` | `mise.lock`, `mise.{py311,py313,py314,py315,node22,node26}.lock` |
| Coverage | `lcov.info` | uploaded, not committed |
| MSRV | `Cargo.toml` `rust-version` | 1.100 |

## 6. Edge Cases and Error Handling

| Case | Behavior | Source |
|------|----------|--------|
| Binding-only PR | `fmt` and `clippy` still run (bindings need them) | `ci.yml` comments on `fmt`/`clippy` |
| Only `ci-gate`-excluded job fails (`semver`) | PR stays mergeable; auto-merge ignores it | `ci.yml`, `dependabot-automerge.yml` |
| Upstream job skipped | Dependent job `if: always() && ...` re-checks `result == 'success'` of `fmt`/`clippy`, so skip of `changes`-gated needs does not hang | `ci.yml` |
| Dependabot major update | Labeled, not merged | `dependabot-automerge.yml` |
| Python 3.15t | Interpreter via setup-python, not mise | `ci.yml` |
| Windows task shell | One command per `run` entry because the shell does not stop on a failing line | `.config/mise/config.toml` comment |
| Codecov outage | Upload failure ignored | `ci.yml` |
| Docs PR run | Builds but never deploys | `docs.yml` |
| Safari WASM | Not in CI (WebDriver unreliable) | `ci.yml` comment, `config.toml` allows `BROWSER=safari` locally |

## 7. Success Criteria

- SC-CI-001: A PR that breaks formatting, clippy, rustdoc links, a test on any OS, MSRV, a license/advisory rule, or a binding build turns `CI Gate` red.
- SC-CI-002: A docs-only or unrelated-path PR runs no Rust job (all `skipped`) and `CI Gate` is green.
- SC-CI-003: `mise run ci` on a fresh clone reproduces CI results.
- SC-CI-004: Regenerating the Node loader without committing it fails CI on ubuntu.
- SC-CI-005: Patch/minor Dependabot PRs merge with no human action once green.

## 8. Agent Boundaries

**Always**: pin new actions by SHA with version comment; add a mise task for any new CI check and reference it from the workflow; refresh every mise lock file after changing a pin (`CONTRIBUTING.md`); keep `ci.yml` filters, `ci-gate.needs` and the `ci` mise task in sync; record workflow-visible changes in `CHANGELOG.md`.
**Ask first**: changing the `ci-gate` required set, the supported Python/Node/OS matrix, MSRV, `deny.toml` license allow-list or `skip` list, Codecov thresholds.
**Never**: use `ring`; add a mutable-tag action; add secrets-based publishing; weaken `-D warnings`; commit generated Node loader changes out of sync with the build; edit published-release workflows without the release owner ([[../release/spec]]).

## 9. Open Questions

> [!note] Documentation inventory (`book/`, mdBook)
> `book/src/SUMMARY.md` orders the chapters from basics to advanced, with bindings, migration and reference sections (#343). Besides it: per-crate READMEs, root `README.md`, `CONTRIBUTING.md`, `.github/SECURITY.md`.

> [!note] Performance claims in the READMEs (resolved by #479)
> Unmeasured speed and memory figures were removed. Original finding:
> The root `README.md` states "8x faster than BeautifulSoup4, 2x faster than Cheerio" and a "40,000x" table, `crates/scrape-cli/README.md` "10-50x", `crates/scrape-wasm/README.md` "1.5-2x faster than DOMParser". No CI job runs the comparison benches. The book carries no such figures since #343.

> [!question] Branch naming differs between documents
> `CONTRIBUTING.md`: `feat/`, `fix/`, `docs/`, `refactor/`, `ci/`. `.claude/rules/branching.md`: `feat|fix|hotfix/{issue}-{slug}`. No CI enforcement of either.

> [!question] Codecov flags never fed
> `.github/codecov.yml` defines `python`, `node`, `wasm` flags and components, but `ci.yml` uploads only `lcov.info` with flag `rust`, and the `rust` flag path is `crates/scrape-core/` while coverage runs for the whole workspace.

> [!note] `ring` in Cargo.lock
> `Cargo.lock` lists `ring 0.17.14` as an optional dependency of `rustls-webpki` that no feature enables: `cargo tree -i ring --workspace --all-features --target all` prints nothing (checked 2026-12-29), and `deny.toml` bans it.

> [!question] SECURITY.md accuracy
> Claims `#![forbid(unsafe_code)]` "where applicable" (workspace lint is `unsafe_code = "deny"`), lists no private contact address ("email the maintainers"), and the supported-version table is edited by hand.

> [!question] Docs workflow path filter
> `docs.yml` has no path filter, so every PR builds docs.

> [!question] ISSUE_TEMPLATE points to a wiki
> `.github/ISSUE_TEMPLATE/config.yml` links `https://github.com/bug-ops/scrape-rs/wiki`, while documentation is the mdBook on GitHub Pages.

## 10. See Also

- [[plan]], [[tasks]]
- [[../release/spec]]
- [[../product/SRS]]
- `CONTRIBUTING.md`, `CLAUDE.md`, `.claude/rules/branching.md`
