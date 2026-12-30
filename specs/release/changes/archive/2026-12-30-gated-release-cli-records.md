---
tags: [sdd, delta, release]
created: 2026-12-30
status: merged
related: ["[[../../spec]]"]
---

# release: gated-release-cli-records

## ADDED

### FR-REL-028: CI gate on the tagged commit
WHEN a tag is released THE `ci-passed` job (permission `actions: read` only) SHALL wait for the CI push run on `main` of the tagged commit and SHALL fail if no such run appears within 5 minutes, if it does not conclude `success`, or if any of its jobs other than the semver signal did not conclude `success` (skipped included). Every publishing job SHALL need `ci-passed`.
**Priority**: must
**Source**: `.github/workflows/release.yml`
**Verified by**: the gate script run by hand against real CI runs; no workflow dry run

## MODIFIED

### FR-REL-007: PyPI trusted publishing

**Old**: WHEN all build and verification jobs (`validate`, `verify-crates`, `build-cli`, `smoke-cli`, `build-python`, `build-python-sdist`, `build-node`, `pack-npm`, `build-wasm`, `collect`) succeeded THE workflow SHALL download the `release-python` artifact into `dist/` and publish with `pypa/gh-action-pypi-publish` using OIDC in environment `pypi`, `skip-existing: true`.

**New**: WHEN all build and verification jobs (`validate`, `ci-passed`, `build-cli`, `smoke-cli`, `build-python`, `build-python-sdist`, `build-node`, `pack-npm`, `build-wasm`, `collect`) succeeded THE workflow SHALL download the `release-python` artifact into `dist/` and publish with `pypa/gh-action-pypi-publish` using OIDC in environment `pypi`, `skip-existing: true`.

### FR-REL-012: WASM package publication

**Old**: WHEN `validate` succeeded THE workflow SHALL, in `build-wasm`, run `wasm-pack build crates/scrape-wasm --target web --release --scope fast-scrape` with wasm-pack 0.15.2, force the package name `@fast-scrape/wasm`, print the `.wasm` size (warn above 512000 bytes, never fail), `npm pack --ignore-scripts` `pkg/` and upload the tarball; `publish-wasm`, after all build and verification jobs (`validate`, `verify-crates`, `build-cli`, `smoke-cli`, `build-python`, `build-python-sdist`, `build-node`, `pack-npm`, `build-wasm`, `collect`), SHALL publish that tarball with provenance and `--ignore-scripts` via the same `scripts/npm-publish-once.sh`.

**New**: WHEN `validate` succeeded THE workflow SHALL, in `build-wasm`, run `wasm-pack build crates/scrape-wasm --target web --release --scope fast-scrape` with wasm-pack 0.15.2, force the package name `@fast-scrape/wasm`, print the `.wasm` size (warn above 512000 bytes, never fail), `npm pack --ignore-scripts` `pkg/` and upload the tarball; `publish-wasm`, after all build and verification jobs (`validate`, `ci-passed`, `build-cli`, `smoke-cli`, `build-python`, `build-python-sdist`, `build-node`, `pack-npm`, `build-wasm`, `collect`), SHALL publish that tarball with provenance and `--ignore-scripts` via the same `scripts/npm-publish-once.sh`.

### FR-REL-003: crates.io publication through OIDC

**Old**: WHEN all build and verification jobs (`validate`, `verify-crates`, `build-cli`, `smoke-cli`, `build-python`, `build-python-sdist`, `build-node`, `pack-npm`, `build-wasm`) succeeded THE workflow SHALL, in environment `crates-io`, obtain a token through `rust-lang/crates-io-auth-action` and publish with `katyo/publish-crates` (`args: --no-verify`, `ignore-unpublished-changes: true`, `publish-delay: 10000`). `verify-crates`, without an OIDC token, SHALL run tests and clippy for `scrape-core` and `scrape-cli` and `cargo package` for both. Only these two crates have `publish = true`.

**New**: WHEN all build and verification jobs (`validate`, `ci-passed`, `build-cli`, `smoke-cli`, `build-python`, `build-python-sdist`, `build-node`, `pack-npm`, `build-wasm`) succeeded THE workflow SHALL, in environment `crates-io`, obtain a token through `rust-lang/crates-io-auth-action` and publish with `katyo/publish-crates` (`args: --no-verify`, `ignore-unpublished-changes: true`, `publish-delay: 10000`). Tests, clippy and `cargo package` are not repeated: the CI run of the commit did them (FR-REL-028). Only these two crates have `publish = true`.

### FR-REL-015: Pinned release tooling

**Old**: WHEN release jobs install tools THE workflow SHALL pin actions by SHA, wasm-pack `0.15.2`, git-cliff `2.14.2` and Node 24, mirroring the mise pins (CONTRIBUTING requires manual sync); `build-node`, and the Linux legs of `build-cli`, SHALL take their tools from the mise lock file through `setup-mise`.

**New**: WHEN release jobs install tools THE workflow SHALL pin actions by SHA, wasm-pack `0.15.2`, git-cliff `2.14.2` and Node 24, mirroring the mise pins (CONTRIBUTING requires manual sync); `build-node`, and the Linux legs of `build-cli`, SHALL take their tools from the mise lock file through `setup-mise`.
The wheel and sdist builds, here and in `python-wheels.yml`, SHALL use the maturin version of `crates/scrape-py/uv.lock` and fail if it cannot be read (#488).

### FR-REL-017: Manifests touched by the bump

**Old**: WHEN a non-dry run executes THE script SHALL update the root `Cargo.toml` version and the `version = "..."` of the `scrape-core` and `scrape-cli` workspace dependency lines, `crates/scrape-node/package.json` (`version` and every `optionalDependencies` value, requires `jq`), the version literals on `bindingPackageVersion` lines of `crates/scrape-node/index.js` (failing if none replaced), `crates/scrape-wasm/package.json`, and each `crates/scrape-node/npm/*/package.json`.

**New**: WHEN a non-dry run executes THE script SHALL update the root `Cargo.toml` version and the `version = "..."` of the `scrape-core` and `scrape-cli` workspace dependency lines, `crates/scrape-node/package.json` (`version` and every `optionalDependencies` value, requires `jq`), the version literals on `bindingPackageVersion` lines of `crates/scrape-node/index.js` (failing if none replaced), `crates/scrape-wasm/package.json`, each `crates/scrape-node/npm/*/package.json`, `version` in `skills/scrape-cli/.claude-plugin/plugin.json` and `metadata.version` in `skills/scrape-cli/SKILL.md`, failing (also with `--dry-run`) if either skill version is missing.

### FR-REL-018: Lock file refresh

**Old**: WHEN a non-dry run executes THE script SHALL run `cargo update --quiet` and refresh `uv.lock` (`uv lock`) and both `pnpm-lock.yaml` files (`pnpm install --lockfile-only`) when the tools exist, ignoring failures of the uv and pnpm steps.

**New**: WHEN a non-dry run executes THE script SHALL run `cargo update --workspace` for the root and `fuzz` lock files and refresh `uv.lock` (`uv lock`) and both `pnpm-lock.yaml` files (`pnpm install --lockfile-only`) when the tools exist, ignoring failures of the uv and pnpm steps.

### FR-REL-024: Release documentation for maintainers

**Old**: WHEN a maintainer prepares a release THE documented procedure SHALL be: bump script, update changelog, `chore(release): X.Y.Z` commit, tag `vX.Y.Z`, push with tags, then tick the post-release verification checklist (crates.io, PyPI, npm node, npm wasm, GitHub Release).

**New**: WHEN a maintainer prepares a release THE documented procedure SHALL be: bump script, update changelog, `chore(release): X.Y.Z` commit, merge the release PR, tag that commit on `main` as `vX.Y.Z`, push the tag, then tick the post-release verification checklist (crates.io, PyPI, npm node, npm wasm, GitHub Release).
