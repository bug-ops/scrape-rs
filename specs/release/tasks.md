---
tags: [sdd, tasks, release]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[../build-ci/tasks]]", "[[../product/SRS]]"]
---

# Release and Publishing Tasks

## Progress

Implemented and confirmed by reading code: T-REL-001 to T-REL-009 (9). Gaps and follow-ups: T-REL-010 to T-REL-020 (11).

```mermaid
flowchart LR
    T1[T-REL-001 validate] --> T2[T-REL-002 crates]
    T1 --> T3[T-REL-003 CLI]
    T1 --> T4[T-REL-004 wheels]
    T1 --> T5[T-REL-005 node]
    T1 --> T6[T-REL-006 wasm]
    T4 --> T7[T-REL-007 gh release]
    T5 --> T7
    T2 --> T7
    T8[T-REL-008 bump script] --> T1
    T9[T-REL-009 changelog/MSRV]
    T2 -.gap.-> T10[T-REL-010 gate crates]
    T7 -.gap.-> T11[T-REL-011 assets]
    T3 -.gap.-> T18[T-REL-018 smoke tests]
    T8 -.gap.-> T13[T-REL-013 bump side effects]
    T16[T-REL-016 CONTRIBUTING]
```

## Implemented

### T-REL-001: Tag validation
**Spec reference**: [[spec#FR-REL-001]], [[spec#FR-REL-002]]
- [x] Trigger pattern and version extraction
- [x] Fails on mismatch with `Cargo.toml`
**Dependencies**: none
**Files**: `.github/workflows/release.yml`
**Complexity**: S

### T-REL-002: crates.io OIDC publication
**Spec reference**: [[spec#FR-REL-003]]
- [x] tests, clippy, OIDC token, publish-crates with delay
- [x] Only `scrape-core` and `scrape-cli` marked `publish = true`
**Dependencies**: T-REL-001
**Files**: `release.yml`, `Cargo.toml`, `crates/scrape-core/Cargo.toml`, `crates/scrape-cli/Cargo.toml`
**Complexity**: S

### T-REL-003: CLI binaries
**Spec reference**: [[spec#FR-REL-004]]
- [x] Five platforms and archives
- [ ] Smoke run of the produced binary (T-REL-018)
**Dependencies**: T-REL-001
**Files**: `release.yml`
**Complexity**: S

### T-REL-004: Python wheels and PyPI
**Spec reference**: [[spec#FR-REL-005]], [[spec#FR-REL-006]], [[spec#FR-REL-007]]
- [x] abi3 + abi3t wheels per platform with count assertion
- [x] sdist; PyPI trusted publishing with `skip-existing`
**Dependencies**: T-REL-001
**Files**: `release.yml`, `crates/scrape-py/pyproject.toml`
**Complexity**: M

### T-REL-005: Node platform packages and npm
**Spec reference**: [[spec#FR-REL-008]], [[spec#FR-REL-009]], [[spec#FR-REL-010]], [[spec#FR-REL-011]]
- [x] Six native builds, version assertions, offline install verification, ordered idempotent publish with provenance
**Dependencies**: T-REL-001
**Files**: `release.yml`, `crates/scrape-node/package.json`, `crates/scrape-node/npm/*`, `crates/scrape-node/scripts/verify-package.sh`
**Complexity**: L

### T-REL-006: WASM publication
**Spec reference**: [[spec#FR-REL-012]]
- [x] Build, rename, size report, idempotent publish
- [ ] Size gate (see T-CI-022 in [[../build-ci/tasks]])
**Dependencies**: T-REL-001
**Files**: `release.yml`, `crates/scrape-wasm/Cargo.toml`
**Complexity**: S

### T-REL-007: GitHub Release and aggregate
**Spec reference**: [[spec#FR-REL-013]], [[spec#FR-REL-014]], [[spec#FR-REL-015]]
- [x] git-cliff notes, install snippets, wheels and CLI archives attached, prerelease flag, `release-success`
**Dependencies**: T-REL-002 to T-REL-006
**Files**: `release.yml`
**Complexity**: M

### T-REL-008: Version bump script
**Spec reference**: [[spec#FR-REL-016]], [[spec#FR-REL-017]], [[spec#FR-REL-018]]
- [x] Argument handling, semver validation, manifests, loader literal, lock refresh, `--dry-run`
**Dependencies**: none
**Files**: `scripts/bump-version.sh`
**Complexity**: M

### T-REL-009: Changelog, commit, MSRV and security conventions
**Spec reference**: [[spec#FR-REL-019]], [[spec#FR-REL-020]], [[spec#FR-REL-021]], [[spec#FR-REL-022]], [[spec#FR-REL-023]], [[spec#FR-REL-025]]
- [x] Keep a Changelog with `[Unreleased]` and PR links
- [x] `rust-version` single source; MSRV checked in CI
- [x] SECURITY.md process exists
**Dependencies**: none
**Files**: `CHANGELOG.md`, `Cargo.toml`, `.github/SECURITY.md`, `.claude/rules/commits-and-issues.md`
**Complexity**: S

## Gaps and follow-ups

### T-REL-010: Gate crates.io publication on builds
**Context**: `publish-crates` needs only `validate`.
**Spec reference**: [[spec#9. Open Questions]]
- [x] Make `publish-crates` depend on `build-cli`, `build-python`, `build-node` or document the intent
**Dependencies**: T-REL-002
**Files**: `release.yml`
**Complexity**: S

### T-REL-011: Decide release assets
- [ ] Attach sdist (and optionally `.node` files) or document exclusion
**Spec reference**: [[spec#FR-REL-013]]
**Dependencies**: T-REL-007
**Files**: `release.yml`
**Complexity**: S

### T-REL-012: Pre-release publishing semantics
- [x] Add `npm publish --tag next` for pre-release versions, anchor prerelease detection on the version not the ref
- [ ] Test the bump and wheel naming with a `-rc.N` version
**Spec reference**: [[spec#FR-REL-016]], [[spec#FR-REL-013]]
**Dependencies**: T-REL-005, T-REL-008
**Files**: `release.yml`, `scripts/bump-version.sh`
**Complexity**: M

### T-REL-013: Narrow bump script side effects
- [x] Replace `cargo update` with `cargo update -w` (workspace only)
- [ ] Stop swallowing `uv lock` and `pnpm` errors
- [ ] Optionally update `SECURITY.md` supported version and docs install snippets, or check them in CI
**Spec reference**: [[spec#FR-REL-018]]
**Dependencies**: T-REL-008
**Files**: `scripts/bump-version.sh`
**Complexity**: S

### T-REL-014: Assert WASM package version
- [ ] Add a check that `pkg/package.json` and `crates/scrape-wasm/package.json` versions equal the tag version
**Spec reference**: [[spec#FR-REL-012]]
**Dependencies**: T-REL-006
**Files**: `release.yml`
**Complexity**: S

### T-REL-015: Test the bump script
- [ ] Add a CI job (or bats/shell test) running `bump-version.sh patch --dry-run` and a real run on a scratch copy, then `git diff --stat` assertions
**Spec reference**: [[spec#FR-REL-016]]
**Dependencies**: T-REL-008
**Files**: `scripts/`, `.github/workflows/ci.yml`
**Complexity**: M

### T-REL-016: Correct CONTRIBUTING.md Releasing section
- [x] Remove token prerequisites, document OIDC/environments, fix dry-run and changelog instructions (delegate to tech-writer)
**Spec reference**: [[spec#FR-REL-024]]
**Dependencies**: none
**Files**: `CONTRIBUTING.md`
**Complexity**: S

### T-REL-017: SECURITY.md accuracy and contact
- [ ] Use `deny` wording, add GitHub private vulnerability reporting link, automate supported-version row
**Spec reference**: [[spec#FR-REL-023]]
**Dependencies**: none
**Files**: `.github/SECURITY.md`
**Complexity**: S

### T-REL-018: Smoke-test wheels and CLI in release
- [ ] After build, install each wheel (both ABIs, including 3.15t) and run an import; run `scrape --version` for CLI archives where the runner can execute them
**Spec reference**: [[spec#FR-REL-004]], [[spec#FR-REL-005]]
**Dependencies**: T-REL-003, T-REL-004
**Files**: `release.yml`
**Complexity**: M

### T-REL-019: Single source for release notes
- [ ] Either add `cliff.toml` consistent with Keep a Changelog or publish the `[Unreleased]`/version section of `CHANGELOG.md` as the release body
**Spec reference**: [[spec#FR-REL-013]]
**Dependencies**: T-REL-007
**Files**: `release.yml`, `CHANGELOG.md` (new `cliff.toml`)
**Complexity**: M

### T-REL-020: Document the MSRV policy
- [ ] State when MSRV may move and that it is a breaking change in 0.x; add to CONTRIBUTING and SECURITY/README
**Spec reference**: [[spec#FR-REL-021]]
**Dependencies**: T-REL-016
**Files**: `CONTRIBUTING.md`, `CHANGELOG.md`
**Complexity**: S

## Change gated-release-cli-records (2026-12-30)

### T-REL-021: Publish only after CI of the tagged commit (#487, #488)
**Spec reference**: [[spec#FR-REL-028]], [[spec#FR-REL-015]]
**Acceptance criteria**:
- [x] The gate script accepts a green run and rejects cancelled, skipped-job and missing runs
- [x] Every publishing job needs `ci-passed`
- [x] The three `maturin-action` steps take the locked version
**Files**: `.github/workflows/{release,python-wheels}.yml`

### T-REL-022: Bump script: workspace lock refresh, next steps, skill versions (#477)
**Spec reference**: [[spec#FR-REL-017]], [[spec#FR-REL-018]], [[spec#FR-REL-024]]
**Acceptance criteria**:
- [x] A dry run and a real run on a scratch copy succeed
**Files**: `scripts/bump-version.sh`, `CONTRIBUTING.md`
