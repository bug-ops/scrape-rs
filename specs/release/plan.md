---
tags: [sdd, plan, release]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[tasks]]", "[[../build-ci/plan]]", "[[../product/SRS]]"]
---

# Release and Publishing Plan

## Architecture

```mermaid
flowchart TD
    DEV[bump-version.sh + CHANGELOG] --> TAG[git tag vX.Y.Z]
    TAG --> VAL[validate: tag == Cargo.toml]
    VAL --> PC[publish-crates: test, clippy, OIDC, publish core+cli]
    VAL --> BC[build-cli x5]
    VAL --> BP[build-python x5: abi3 + abi3t]
    VAL --> BS[build-python-sdist]
    VAL --> BN[build-node x6]
    VAL --> PW[publish-wasm]
    BP --> PP[publish-pypi]
    BS --> PP
    BN --> PN[publish-npm: assert, verify-package, ordered publish]
    PC --> GR[github-release: git-cliff notes + assets]
    PP --> GR
    PN --> GR
    PW --> GR
    BC --> GR
    GR --> OK[release-success]
    PC --> OK
    PP --> OK
    PN --> OK
    PW --> OK
    BC --> OK
    MAIN[push main] --> DOCS[docs.yml: Pages deploy]
```

## Key Design Decisions

| Decision | What the code does | Why | Where |
|----------|--------------------|-----|-------|
| Tag-driven release | Trigger `v*.*.*`, tag version equals `Cargo.toml` | One source of truth (workspace version) | `release.yml` `validate` |
| OIDC everywhere | `id-token: write`; crates-io-auth-action, PyPI trusted publisher, npm `--provenance` | No stored secrets | `release.yml` |
| Idempotent publishing | `skip-existing`, `ignore-unpublished-changes`, `scripts/npm-publish-once.sh` via `npm view` | Re-run after partial failure | `release.yml`, CHANGELOG #336 |
| Platform npm packages | Main package plus `optionalDependencies` pinned to the same version; main published last | Install never sees a main package without binaries | `release.yml`, `crates/scrape-node/package.json` |
| Verify what is published | `verify-package.sh` produces tarballs that are then published | Test the artifact, not the source tree | `crates/scrape-node/scripts/verify-package.sh` |
| Two stable-ABI wheels | `cp311-abi3` and `cp315-abi3.abi3t` per platform, count asserted | Python 3.11+ and free-threaded 3.15t without a wheel per minor | `release.yml`, CHANGELOG #321/#333 |
| WASM built at publish time | `wasm-pack ... --scope fast-scrape`; name forced with `npm pkg set` | wasm-pack names package from crate | `release.yml` |
| Release notes from git-cliff | Not from `CHANGELOG.md` | Automate GitHub text | `release.yml` |
| Manual version bump script | sed/jq edits across manifests | No cargo-release in the polyglot repo | `scripts/bump-version.sh` |
| Node loader pinned by script | `bindingPackageVersion` literals replaced and verified | napi-generated loader embeds version | `bump-version.sh` `update_node_loader` |

## Project Structure

```
.github/workflows/release.yml     tag workflow (688 lines, 12 jobs)
.github/workflows/docs.yml        Pages deploy on main
scripts/bump-version.sh           version bump
crates/scrape-node/package.json, npm/*/package.json, index.js, scripts/{verify-package.sh,run-tests.mjs}
crates/scrape-wasm/package.json, Cargo.toml ([package.metadata.wasm-pack.profile.release])
crates/scrape-py/pyproject.toml   maturin, dynamic version
Cargo.toml                        [workspace.package] version, rust-version, publish
CHANGELOG.md  CONTRIBUTING.md  .github/SECURITY.md  LICENSE-MIT  LICENSE-APACHE
```

## API Design (interfaces)

| Interface | Input | Output |
|-----------|-------|--------|
| `scripts/bump-version.sh <version|major|minor|patch> [--dry-run]` | Argument | Edited manifests, lock files, "Next steps" hint; exit 1 on bad input |
| `verify-package.sh <platform> [tarball-dir]` | Platform id, optional output dir | Tarballs (main, platform); exit non-zero on any failed check |
| Tag `vX.Y.Z` | Git push | Registry artifacts + GitHub Release |
| Release job outputs | `validate.outputs.version` | Consumed by npm, wasm, github-release |

## Testing Strategy

- Pre-publish tests: `cargo test -p scrape-core --all-features`, `cargo test -p scrape-cli`, clippy (only these two crates, linux).
- Node: `verify-package.sh` installs and executes the packed tarballs.
- Python: wheel count assertion only.
- Bump script: `--dry-run`; no automated tests.
- Gaps tracked in [[tasks]] T-REL-010 to T-REL-020.

## Performance

Jobs run in parallel after `validate`; timeouts 10 to 45 minutes; rust-cache keys per platform; `sccache: false` for maturin. Release profile: `lto = true`, `codegen-units = 1`, `strip = true` (`Cargo.toml`). WASM: `wasm-opt -Oz` with bulk-memory and nontrapping-float flags.

## Security

OIDC trusted publishing for crates.io, PyPI (environment `pypi`) and npm (environment `npm`); provenance attestations; SHA-pinned actions; top-level `contents: write` narrowed to `contents: read` for publish jobs that need only OIDC. Weak spots: `validate` and several jobs check out with credentials persisted; `validate` interpolates `github.ref_name` directly into shell (tag pattern restricts content). PQC: no cryptography is implemented by release code; `ring` is banned in `deny.toml`.

## Constitution Compliance

| Rule | Status |
|------|--------|
| `unsafe_code = "deny"`, no unwrap/expect, `missing_docs`, pedantic + nursery | Enforced pre-merge by CI; release re-runs clippy with `-D warnings` on core and CLI only |
| Docs build gate | `docs:api` in CI and docs workflow, not in release |
| CHANGELOG with PR links | Observed in all `[Unreleased]` entries; not enforced |
| Conventional Commits | `.claude/rules/commits-and-issues.md`; `git log` complies |
| SHA-pinned actions | Satisfied |

## Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| Crates published before other builds finish | Partial, irreversible release | Idempotent re-run completes other channels |
| Tagged commit not required to have green CI | Broken release | Maintainer discipline |
| Manifest drift (WASM, docs, SECURITY) | Wrong versions advertised | Partial asserts; none for WASM/docs |
| CONTRIBUTING misleads maintainers | Failed or insecure release attempts | T-REL-016 |
| Untested wheels/CLI binaries | Broken artifacts shipped | T-REL-018 |
| Release notes diverge from CHANGELOG | Inconsistent history | T-REL-019 |

## Contracts

| Item | Precondition | Postcondition | Undefined |
|------|--------------|---------------|-----------|
| `validate` | Tag `vX.Y.Z`; `Cargo.toml` has `version = ` at line start | `outputs.version = X.Y.Z` or job fails | Tags not starting with `v`; first `version =` not workspace version |
| `bump-version.sh` | Run from any cwd in repo; `Cargo.toml` readable; `jq` for optionalDeps | Listed manifests at new version; loader literal replaced or exit 1 | Dirty tree, partial failure mid-way (no rollback) |
| `validate_semver` | String | Accepts `N.N.N[-pre][+build]` | Leading `v`, 4-part versions (rejected) |
| `scripts/npm-publish-once.sh` | npm authenticated by OIDC; `VERSION` set | Package present at `VERSION` or exit non-zero | Registry eventual consistency after publish |
| `verify-package.sh` | `.node` binary for platform present | Tarballs verified and left in `tarball-dir` | Platforms other than the one passed |
| `publish-npm` assertions | Main and platform manifests in sync | All six platform names/versions equal tag version | Added platform missing from `optionalDependencies` |
| Wheel assertion | maturin output in `dist/` | Exactly one abi3 and one abi3t wheel | Additional wheel types |
| `github-release` | All publish jobs succeeded | Release with wheels and CLI archives | sdist/`.node` not attached |
