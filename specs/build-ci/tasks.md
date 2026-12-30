---
tags: [sdd, tasks, build-ci]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[../release/tasks]]", "[[../product/SRS]]"]
---

# Build, CI and Tooling Tasks

## Progress

Implemented and confirmed by reading the files: T-CI-001 to T-CI-016 (16). Open gaps and follow-ups: T-CI-017 to T-CI-026 (10).

```mermaid
flowchart LR
    T1[T-CI-001 changes] --> T2[T-CI-002 Rust gates]
    T1 --> T3[T-CI-003 test matrix]
    T1 --> T4[T-CI-004 bindings]
    T2 --> T3
    T2 --> T4
    T3 --> T5[T-CI-005 gate]
    T4 --> T5
    T6[T-CI-006 mise] --> T2
    T6 --> T3
    T7[T-CI-007 deny] --> T5
    T5 --> T8[T-CI-008 dependabot]
    T9[T-CI-009 docs]
    T17[T-CI-017 gap fuzz] --> T19[T-CI-019]
```

## Implemented

### T-CI-001: Path-based change detection
**Context**: `changes` job and filters.
**Spec reference**: [[spec#FR-CI-001]], [[spec#FR-CI-002]]
- [x] Six outputs defined; `core` anchor reused by `rust`
- [x] `rustfmt.toml`, `deny.toml`, `.cargo/**` trigger Rust jobs (#336)
**Dependencies**: none
**Files**: `.github/workflows/ci.yml`
**Complexity**: S

### T-CI-002: Rust quality gates
**Spec reference**: [[spec#FR-CI-003]], [[spec#FR-CI-004]], [[spec#FR-CI-005]], [[spec#FR-CI-007]]
- [x] fmt, clippy, clippy-all + rustdoc, MSRV jobs present
- [x] MSRV read from `Cargo.toml`
**Dependencies**: T-CI-001, T-CI-006
**Files**: `ci.yml`, `.config/mise/config.toml`, `rustfmt.toml`, `clippy.toml`
**Complexity**: M

### T-CI-003: Rust test matrix
**Spec reference**: [[spec#FR-CI-008]], [[spec#FR-CI-009]]
- [x] nextest on 3 OS, both feature sets; bench compile; CLI release build
**Dependencies**: T-CI-002
**Files**: `ci.yml`
**Complexity**: S

### T-CI-004: Binding matrices
**Spec reference**: [[spec#FR-CI-010]], [[spec#FR-CI-011]], [[spec#FR-CI-012]], [[spec#FR-CI-013]]
- [x] Python 3.11 to 3.15 and 3.15t; Node 22/24/26; WASM chrome/firefox
- [x] Node loader drift check and d.ts check
**Dependencies**: T-CI-002
**Files**: `ci.yml`, `.config/mise/config.*.toml`
**Complexity**: M

### T-CI-005: Aggregate gate and concurrency
**Spec reference**: [[spec#FR-CI-016]], [[spec#FR-CI-017]]
- [x] Gate fails on failure/cancelled, passes skipped
- [x] Cancel-in-progress, timeouts, read-only permissions
**Dependencies**: T-CI-003, T-CI-004
**Files**: `ci.yml`
**Complexity**: S

### T-CI-006: mise task catalog and locked tools
**Spec reference**: [[spec#FR-CI-019]], [[spec#FR-CI-020]], [[spec#FR-CI-021]]
- [x] Tasks for each CI job; `ci` aggregate task
- [x] Lock files per environment; mise bootstrap checksum-pinned
**Dependencies**: none
**Files**: `.config/mise/*`, `.github/actions/setup-mise/action.yml`
**Complexity**: M

### T-CI-007: Dependency policy
**Spec reference**: [[spec#FR-CI-006]], [[spec#FR-CI-025]]
- [x] Licenses, bans (`ring`, `failure`), registries, documented skips
**Dependencies**: none
**Files**: `deny.toml`
**Complexity**: S

### T-CI-008: Dependabot and automation
**Spec reference**: [[spec#FR-CI-022]], [[spec#FR-CI-023]], [[spec#FR-CI-024]]
- [x] Five ecosystems weekly; auto-merge patch/minor; major labelled; labeler
**Dependencies**: T-CI-005
**Files**: `.github/dependabot.yml`, `dependabot-automerge.yml`, `labeler.yml` (both)
**Complexity**: S

### T-CI-009: Documentation workflow
**Spec reference**: [[spec#FR-CI-027]]
- [x] rustdoc + doctests + mdBook, deploy on main only
**Dependencies**: T-CI-006
**Files**: `.github/workflows/docs.yml`, `book/book.toml`
**Complexity**: S

### T-CI-010: Coverage and semver signal
**Spec reference**: [[spec#FR-CI-014]], [[spec#FR-CI-015]], [[spec#FR-CI-028]]
- [x] llvm-cov upload non-failing; semver job excluded from gate
**Dependencies**: T-CI-002
**Files**: `ci.yml`, `.github/codecov.yml`
**Complexity**: S

### T-CI-011: Action pinning and least privilege
**Spec reference**: [[spec#FR-CI-018]], [[spec#NFR-SEC-CI-001]], [[spec#NFR-SEC-CI-002]]
- [x] All `uses:` SHA-pinned (visually verified in all five workflows and the composite action)
**Dependencies**: none
**Files**: `.github/workflows/*`
**Complexity**: S

### T-CI-012: Compiler and lint baseline
**Spec reference**: [[spec#FR-CI-026]]
- [x] toolchain, rustfmt, clippy, cargo warnings config, workspace lints
**Dependencies**: none
**Files**: `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `.cargo/config.toml`, `Cargo.toml`
**Complexity**: S

### T-CI-013: Benchmarks present and compile-checked
**Spec reference**: [[spec#FR-CI-030]]
- [x] Eleven bench targets declared, `bench:build` in CI
**Dependencies**: T-CI-003
**Files**: `crates/scrape-core/Cargo.toml`, `crates/scrape-core/benches/*`, `benches/*`
**Complexity**: S

### T-CI-014: Shared cross-binding cases
**Spec reference**: [[spec#FR-CI-031]]
- [x] `tests/shared/test_cases.json` consumed by four test suites
**Dependencies**: none
**Files**: `tests/shared/test_cases.json`, `tests/integration/mod.rs`, binding test files
**Complexity**: S

### T-CI-015: Fuzz targets exist
**Spec reference**: [[spec#FR-CI-029]]
- [x] `parse_fuzzer`, `selector_fuzzer` source present
- [x] Wired into CI (`ci.yml` job `fuzz`, see T-CI-019)
**Dependencies**: none
**Files**: `fuzz/**`
**Complexity**: S

### T-CI-016: Repository hygiene files
**Spec reference**: [[spec#FR-CI-032]], [[spec#FR-CI-033]]
- [x] `.gitattributes`, PR template, issue forms
**Dependencies**: none
**Files**: `.gitattributes`, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/ISSUE_TEMPLATE/*`
**Complexity**: S

## Gaps and follow-ups

### T-CI-017: Correct CONTRIBUTING.md release section
**Context**: documents tokens, `dry_run` dispatch and `git cliff >> CHANGELOG.md` that do not exist (see [[spec#9. Open Questions]]).
**Spec reference**: [[spec#FR-CI-020]]
- [x] Remove `CARGO_REGISTRY_TOKEN`/`NPM_TOKEN`; describe OIDC and GitHub environments `pypi`, `npm`
- [x] Remove or implement `workflow_dispatch dry_run`
- [x] Fix the changelog instruction
**Dependencies**: [[../release/tasks]] T-REL-016
**Files**: `CONTRIBUTING.md` (delegate to tech-writer)
**Complexity**: S

### T-CI-018: Reconcile docs with CI-verified support matrix
**Context**: Node 20 claim, performance table, "10-50x", WASM size, stale `CLAUDE.md`.
**Spec reference**: [[spec#9. Open Questions]]
- [x] Decide Node minimum (raise `engines` to 22 or add a Node 20 CI leg)
- [x] Remove or source performance claims
- [x] Update `CLAUDE.md` Python range and `mmap`
**Dependencies**: none
**Files**: `README.md`, `crates/*/README.md`, `crates/scrape-node/package.json`, `CLAUDE.md`
**Complexity**: M

### T-CI-019: Run fuzz targets in CI or on a schedule
- [x] Add a mise task (`fuzz`) and a scheduled workflow with a time budget
- [x] Add `fuzz/` to Dependabot or remove it from the `rust` filter
**Spec reference**: [[spec#FR-CI-029]]
**Dependencies**: T-CI-015
**Files**: `fuzz/**`, `.config/mise/config.toml`, `.github/workflows/`
**Complexity**: M

### T-CI-020: Feed or remove unused Codecov flags
- [ ] Upload python/node/wasm coverage or drop the flags/components; align `rust` flag path to the workspace
**Spec reference**: [[spec#FR-CI-028]]
**Dependencies**: none
**Files**: `.github/codecov.yml`, `ci.yml`
**Complexity**: S

### T-CI-021: Test the pipeline definitions
**Status**: `zizmor` runs in CI (#401); the consistency check is still open.
- [ ] Add a CI check that `ci.yml` `ci-gate.needs`, the `ci` mise task and path filters stay consistent (script or `actionlint`)
- [x] Run `actionlint`/`zizmor` on workflows
**Spec reference**: [[spec#FR-CI-016]]
**Dependencies**: T-CI-005
**Files**: `.github/workflows/`, `scripts/`
**Complexity**: M

### T-CI-022: Size budget gate for WASM
- [ ] Make the 500KB budget fail CI (currently warning-only in release, manual script)
**Spec reference**: [[spec#9. Open Questions]]
**Dependencies**: T-CI-004
**Files**: `ci.yml`, `crates/scrape-wasm/scripts/analyze-size.sh`
**Complexity**: S

### T-CI-023: Verify `ring` absence
- [x] Run `cargo tree -i ring --workspace --all-features --target all` and record result; explain `rustls-webpki` lock edge (empty; see [[spec#9. Open Questions]])
**Spec reference**: [[spec#NFR-SEC-CI-004]]
**Dependencies**: none
**Files**: `Cargo.lock`, `deny.toml`
**Complexity**: S

### T-CI-024: Docs workflow tuning
- [ ] Path-filter the docs job; use `rust-cache` like ci.yml (separate concurrency groups for PR and deploy are done, #343)
**Spec reference**: [[spec#FR-CI-027]]
**Dependencies**: T-CI-009
**Files**: `.github/workflows/docs.yml`
**Complexity**: S

### T-CI-025: Unify branch naming guidance
- [ ] One convention across `CONTRIBUTING.md` and `.claude/rules/branching.md`
**Spec reference**: [[spec#9. Open Questions]]
**Dependencies**: none
**Files**: `CONTRIBUTING.md`, `.claude/rules/branching.md`
**Complexity**: S

### T-CI-026: Fix SECURITY.md claims and contact
**Status**: #399: `scrape-core` and `scrape-cli` use `forbid(unsafe_code)`, which `SECURITY.md` now states for those crates, and a private reporting link was added.
- [x] Replace `forbid(unsafe_code)` wording with `deny`; add a concrete private reporting channel (GitHub private advisories)
**Spec reference**: [[spec#9. Open Questions]]
**Dependencies**: [[../release/tasks]] T-REL-017
**Files**: `.github/SECURITY.md`
**Complexity**: S

## Change gated-release-cli-records (2026-12-30)

### T-CI-027: CI as the release gate (#487, #490, #489)
**Spec reference**: [[spec#FR-CI-009]], [[spec#FR-CI-017]], [[spec#FR-CI-039]]
**Acceptance criteria**:
- [x] `zizmor` and `actionlint` accept the workflows
- [x] `cargo package` of both crates succeeds locally
- [x] zig 0.17.1 builds meet the glibc 2.28 floor
- [x] The WASM size budget test reads `ci.yml`
**Files**: `.github/workflows/{ci,python-wheels}.yml`, `.config/mise/`, `tests/accept_release.rs`
