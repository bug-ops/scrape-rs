---
tags: [sdd, spec, release]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[../build-ci/spec]]", "[[../product/SRS]]"]
---

# Release and Publishing Specification

## 1. Overview

### Problem

One tag must produce consistent, signed-provenance artifacts in five registries or channels: crates.io (`scrape-core`, `scrape-cli`), PyPI (`fast-scrape`), npm (`@fast-scrape/node` plus six platform packages, `@fast-scrape/wasm`), GitHub Releases (CLI archives, wheels) and GitHub Pages (docs). Versions live in many manifests and must agree.

### Goal

Document the release process as implemented by `.github/workflows/release.yml`, `scripts/bump-version.sh`, `crates/scrape-node/scripts/verify-package.sh`, the manifests, `CHANGELOG.md`, `CONTRIBUTING.md` (Releasing), `.github/SECURITY.md` and `.github/workflows/docs.yml`; and where the documented process differs from the code.

### Out of Scope

- CI checks run on PRs ([[../build-ci/spec]]).
- Library behavior and API ([[../product/SRS]] and capability specs).
- Docs content authoring.

## 2. User Stories

### US-REL-001: Cut a release with one tag
AS A maintainer I WANT to push `vX.Y.Z` SO THAT all artifacts are built and published.
- GIVEN manifests bumped to `X.Y.Z` and committed
- WHEN I push tag `vX.Y.Z`
- THEN `validate` passes and publishing jobs start.

### US-REL-002: Refuse a mismatched tag
AS A maintainer I WANT a tag that disagrees with `Cargo.toml` to stop the release SO THAT wrong versions are never published.
- GIVEN tag `v0.3.1` and workspace version `0.3.0`
- WHEN `validate` runs
- THEN it exits 1 and no job that `needs: validate` runs.

### US-REL-003: Re-run a failed release safely
AS A maintainer I WANT to re-run the workflow after a partial failure SO THAT already published packages are skipped.
- GIVEN `@fast-scrape/node-linux-x64-gnu@X.Y.Z` is already on npm
- WHEN `publish-npm` runs again
- THEN it prints "already published" and continues with the remaining packages.

### US-REL-004: Bump all manifests consistently
AS A maintainer I WANT `scripts/bump-version.sh <version|major|minor|patch>` to update every manifest SO THAT the tag check and npm consistency checks pass.
- GIVEN current version `0.2.14`
- WHEN I run `./scripts/bump-version.sh minor`
- THEN workspace, internal dependency pins, Node main and platform packages, WASM package.json and the Node loader literal become `0.3.0`.

### US-REL-005: Users install from any channel
AS A user I WANT `pip install fast-scrape`, `npm install @fast-scrape/node`, `cargo install scrape-cli` or a GitHub archive to work on supported platforms.
- GIVEN a published release
- WHEN I install on linux x64/arm64, macOS x64/arm64 or windows x64
- THEN a matching binary or wheel exists.

### US-REL-006: Report a vulnerability privately
AS A security researcher I WANT a documented private channel and response timeline.
- GIVEN a vulnerability in a supported version
- WHEN I report it per `.github/SECURITY.md`
- THEN acknowledgment within 48 hours and an assessment within 7 days are promised.

## 3. Functional Requirements

### FR-REL-001: Tag trigger
WHEN a tag matching `v*.*.*` is pushed THE release workflow SHALL start, never cancel an in-progress run of the same ref (`cancel-in-progress: false`), with default permissions `contents: read`. Only publish and attestation jobs SHALL request `id-token: write`, and only `github-release` `contents: write`. Checkouts SHALL use `persist-credentials: false`, and no job SHALL restore a build cache.
**Priority**: must
**Source**: `.github/workflows/release.yml` (`on`, `concurrency`, `permissions`)
**Verified by**: none found

### FR-REL-002: Tag and manifest agreement
WHEN `validate` runs THE workflow SHALL reject a ref name that does not match `^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$`, derive `version` by stripping `v`, read the first `version = ` line of `Cargo.toml`, and fail when they differ; downstream jobs SHALL consume `needs.validate.outputs.version`. Ref-derived values SHALL reach shell scripts only through `env:`.
**Priority**: must
**Source**: `release.yml` job `validate`
**Verified by**: none found

### FR-REL-003: crates.io publication through OIDC
WHEN all build and verification jobs (`validate`, `ci-passed`, `build-cli`, `smoke-cli`, `build-python`, `build-python-sdist`, `build-node`, `pack-npm`, `build-wasm`) succeeded THE workflow SHALL, in environment `crates-io`, obtain a token through `rust-lang/crates-io-auth-action` and publish with `katyo/publish-crates` (`args: --no-verify`, `ignore-unpublished-changes: true`, `publish-delay: 10000`). Tests, clippy and `cargo package` are not repeated: the CI run of the commit did them (FR-REL-028). Only these two crates have `publish = true`.
**Priority**: must
**Source**: `release.yml` jobs `ci-passed`, `publish-crates`; `Cargo.toml` (`publish = false`); `crates/scrape-core/Cargo.toml`, `crates/scrape-cli/Cargo.toml` (`publish = true`)
**Verified by**: none found

### FR-REL-004: CLI binaries for five platforms
WHEN `validate` succeeded THE workflow SHALL build `scrape` in release mode for linux-x86_64 and linux-aarch64 (`cargo zigbuild`, glibc 2.28 floor, checked by `scripts/check-glibc-floor.sh`), darwin-x86_64, darwin-aarch64 and windows-x86_64 and archive as `scrape-<name>.tar.gz` (unix) or `.zip` (windows), retention 7 days. `smoke-cli` SHALL run both Linux archives in `debian:12-slim` on a runner of the same architecture.
**Priority**: must
**Source**: `release.yml` jobs `build-cli`, `smoke-cli`
**Verified by**: `smoke-cli` (Linux archives only)

### FR-REL-005: Python wheels, two stable ABIs per platform
WHEN `validate` succeeded THE workflow SHALL, through the reusable `python-wheels.yml` (also run, without publishing, on pull requests that touch the wheel build), build one `abi3` and one `abi3t` wheel for each of linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64, windows-x86_64, musllinux-x86_64, musllinux-aarch64 and windows-aarch64, assert each platform tag and smoke-test the musllinux and Windows arm64 wheels.
**Priority**: must
**Source**: `.github/workflows/python-wheels.yml`, `release.yml`
**Verified by**: `crates/scrape-core/tests/accept_release.rs`; musllinux x86_64 and Windows arm64 are proven only by CI

### FR-REL-006: Python sdist
WHEN `validate` succeeded THE workflow SHALL build an sdist with `maturin sdist -m crates/scrape-py/Cargo.toml`.
**Priority**: must
**Source**: `release.yml` job `build-python-sdist`
**Verified by**: none found

### FR-REL-007: PyPI trusted publishing
WHEN all build and verification jobs (`validate`, `ci-passed`, `build-cli`, `smoke-cli`, `build-python`, `build-python-sdist`, `build-node`, `pack-npm`, `build-wasm`, `collect`) succeeded THE workflow SHALL download the `release-python` artifact into `dist/` and publish with `pypa/gh-action-pypi-publish` using OIDC in environment `pypi`, `skip-existing: true`.
**Priority**: must
**Source**: `release.yml` job `publish-pypi`
**Verified by**: none found

### FR-REL-026: Release file check
WHEN the CLI, wheel and sdist builds succeeded THE workflow SHALL, in `collect` (no identity), check that each `cli-*` and `wheels-*` artifact holds exactly its expected files and that no other file exists, and only then upload `release-cli` and `release-python`. `publish-pypi`, `attest-cli` and `github-release` SHALL take their files from these two artifacts only.
**Priority**: must
**Source**: `release.yml` job `collect`, `scripts/check-release-files.sh`
**Verified by**: none found

### FR-REL-008: Node.js native builds for six platforms
WHEN `validate` succeeded THE workflow SHALL build `scrape-node` for linux-x64-gnu, linux-x64-musl, linux-arm64-gnu, linux-arm64-musl, darwin-x64, darwin-arm64, win32-x64-msvc and win32-arm64-msvc, verify loading on the new and musl rows (musl in a Node Alpine container) and upload the addons.
**Priority**: must
**Source**: `.github/workflows/release.yml`
**Verified by**: `accept_release.rs`

### FR-REL-009: npm platform-package consistency
WHEN `pack-npm` prepares packages THE workflow SHALL assert that the main package version equals the tag version and that, for every `optionalDependencies` entry, the platform manifest name, version and pinned dependency version all equal the tag version, then copy `scrape-rs.<platform>.node` into `npm/<platform>/`.
**Priority**: must
**Source**: `release.yml` job `pack-npm` step "Prepare platform packages"; `crates/scrape-node/package.json`, `crates/scrape-node/npm/*/package.json`
**Verified by**: the node assertions inside the step

### FR-REL-010: Package verification before publishing
WHEN platform packages are prepared THE `pack-npm` job (no OIDC token) SHALL run `scripts/verify-package.sh linux-x64-gnu <dir>`, which packs the main and platform tarballs, requires `index.js`, `index.d.ts`, `package.json` and the `.node` file in them, installs both offline into an empty consumer (unreachable registry), loads via `require` and ESM `import`, and asserts `new Soup("<p>x</p>").find("p").text === "x"`, then pack the other platform packages; `publish-npm` SHALL publish exactly the uploaded tarballs.
**Priority**: must
**Source**: `crates/scrape-node/scripts/verify-package.sh`; `release.yml`
**Verified by**: the script (self-checking); CHANGELOG #321 "ships its loader and type files"

### FR-REL-011: Idempotent ordered npm publication
WHEN publishing to npm THE workflow SHALL publish `@fast-scrape/node-linux-x64-gnu`, then every other platform package, then `@fast-scrape/node` last, each with `--access public --provenance` through `scripts/npm-publish-once.sh`, which the WASM publication uses too: it skips a name@version that `npm view` already reports and stops on any other failure before the main package. The publish jobs check out only `scripts`, without persisted credentials.
**Priority**: must
**Source**: `release.yml` step "Publish packages"; `scripts/npm-publish-once.sh`
**Verified by**: none found; CHANGELOG #333 "Release stops when an npm platform package is missing or fails to publish"

### FR-REL-012: WASM package publication
WHEN `validate` succeeded THE workflow SHALL, in `build-wasm`, run `wasm-pack build crates/scrape-wasm --target web --release --scope fast-scrape` with wasm-pack 0.15.2, force the package name `@fast-scrape/wasm`, print the `.wasm` size (warn above 512000 bytes, never fail), `npm pack --ignore-scripts` `pkg/` and upload the tarball; `publish-wasm`, after all build and verification jobs (`validate`, `ci-passed`, `build-cli`, `smoke-cli`, `build-python`, `build-python-sdist`, `build-node`, `pack-npm`, `build-wasm`, `collect`), SHALL publish that tarball with provenance and `--ignore-scripts` via the same `scripts/npm-publish-once.sh`.
**Priority**: must
**Source**: `release.yml` jobs `build-wasm`, `publish-wasm`
**Verified by**: none found

### FR-REL-013: GitHub Release
WHEN the four publish jobs, `attest-cli` and `build-cli` succeeded THE workflow SHALL generate notes with `git cliff --latest --strip header` (or `--unreleased` when no previous tag), append install snippets for Cargo, pip, npm, WASM and registry links, and create a GitHub Release named `Release vX.Y.Z` with `release-artifacts/python/*.whl`, `cli/*.tar.gz` and `cli/*.zip`, marking it prerelease when the ref contains `alpha`, `beta` or `rc`. `attest-cli` SHALL attest the CLI archives with `actions/attest-build-provenance` (a classical signature, see issue #428).
**Priority**: must
**Source**: `release.yml` jobs `attest-cli`, `github-release`
**Verified by**: none found

### FR-REL-014: Aggregated result
WHEN the workflow ends THE `release-success` job SHALL fail unless every other job concluded `success`.
**Priority**: should
**Source**: `release.yml` job `release-success`
**Verified by**: none found

### FR-REL-015: Pinned release tooling
WHEN release jobs install tools THE workflow SHALL pin actions by SHA, wasm-pack `0.15.2`, git-cliff `2.14.2` and Node 24, mirroring the mise pins (CONTRIBUTING requires manual sync); `build-node`, and the Linux legs of `build-cli`, SHALL take their tools from the mise lock file through `setup-mise`.
The wheel and sdist builds, here and in `python-wheels.yml`, SHALL use the maturin version of `crates/scrape-py/uv.lock` and fail if it cannot be read (#488).
**Priority**: should
**Source**: `release.yml`; `.config/mise/config.toml` header comment
**Verified by**: none found

### FR-REL-016: Version bump script
WHEN `./scripts/bump-version.sh <version|major|minor|patch> [--dry-run]` runs THE script SHALL read the first `version = ` of the root `Cargo.toml`, compute or accept the new version, validate it against a semver regex (optional pre-release and build metadata), and exit 1 on a missing argument or invalid version.
**Priority**: must
**Source**: `scripts/bump-version.sh` (`get_current_version`, `calculate_version`, `validate_semver`)
**Verified by**: none found; `--dry-run` is the only built-in check

### FR-REL-017: Manifests touched by the bump
WHEN a non-dry run executes THE script SHALL update the root `Cargo.toml` version and the `version = "..."` of the `scrape-core` and `scrape-cli` workspace dependency lines, `crates/scrape-node/package.json` (`version` and every `optionalDependencies` value, requires `jq`), the version literals on `bindingPackageVersion` lines of `crates/scrape-node/index.js` (failing if none replaced), `crates/scrape-wasm/package.json`, each `crates/scrape-node/npm/*/package.json`, `version` in `skills/scrape-cli/.claude-plugin/plugin.json` and `metadata.version` in `skills/scrape-cli/SKILL.md`, failing (also with `--dry-run`) if either skill version is missing.
**Priority**: must
**Source**: `scripts/bump-version.sh` (`update_*` functions, `main`)
**Verified by**: none found

### FR-REL-018: Lock file refresh
WHEN a non-dry run executes THE script SHALL run `cargo update --workspace` for the root and `fuzz` lock files and refresh `uv.lock` (`uv lock`) and both `pnpm-lock.yaml` files (`pnpm install --lockfile-only`) when the tools exist, ignoring failures of the uv and pnpm steps.
**Priority**: should
**Source**: `scripts/bump-version.sh` (`update_lockfiles`)
**Verified by**: none found

### FR-REL-019: Changelog discipline
WHEN a PR changes behavior THE contributor SHALL add one line under `## [Unreleased]` in `CHANGELOG.md` (Keep a Changelog sections: Breaking Changes, Added, Fixed, Changed, Dependencies) ending with the PR number.
**Priority**: must
**Source**: `CHANGELOG.md` (structure and entries #321, #333, #336); `.claude/rules/branching.md`
**Verified by**: none found (no CI check enforces it)

### FR-REL-020: Conventional commits and PR titles
WHEN a commit or PR is created THE contributor SHALL use Conventional Commits with crate scopes (`core`, `cli`, `py`, `node`, `wasm`, `ci`); `!` or `BREAKING CHANGE:` denotes a breaking change.
**Priority**: should
**Source**: `.claude/rules/commits-and-issues.md`, `CONTRIBUTING.md` (PR Title), `git log` (`fix!: ... (#336)`)
**Verified by**: none found

### FR-REL-021: MSRV is a single declared value
WHEN the minimum Rust version changes THE maintainers SHALL edit only `rust-version` in the root `Cargo.toml` (inherited by every crate); CI derives the MSRV toolchain from it; MSRV raises are recorded under Breaking Changes (1.88 to 1.100 in #321).
**Priority**: must
**Source**: `Cargo.toml` (`rust-version = "1.100"`), `crates/*/Cargo.toml` (`rust-version.workspace = true`), `.config/mise/config.toml` task `msrv`, `CHANGELOG.md`
**Verified by**: CI job `MSRV` ([[../build-ci/spec#FR-CI-007]])

### FR-REL-022: Documentation deploy as part of release surface
WHEN `main` is updated THE docs workflow SHALL deploy mdBook plus rustdoc to GitHub Pages (no tag dependency).
**Priority**: should
**Source**: `.github/workflows/docs.yml`
**Verified by**: none found; see [[../build-ci/spec#FR-CI-027]]

### FR-REL-023: Security policy
WHEN a vulnerability is reported THE project SHALL follow `.github/SECURITY.md`: GitHub private vulnerability reporting (no public issue), acknowledgment within 48 hours, assessment within 7 days, resolution targets Critical 7 / High 14 / Medium 30 / Low 90 days, coordinated disclosure via GitHub Security Advisories; supported version `0.3.x`.
**Priority**: should
**Source**: `.github/SECURITY.md`
**Verified by**: none found

### FR-REL-024: Release documentation for maintainers
WHEN a maintainer prepares a release THE documented procedure SHALL be: bump script, update changelog, `chore(release): X.Y.Z` commit, merge the release PR, tag that commit on `main` as `vX.Y.Z`, push the tag, then tick the post-release verification checklist (crates.io, PyPI, npm node, npm wasm, GitHub Release).
**Priority**: should
**Source**: `CONTRIBUTING.md` "Releasing"; `scripts/bump-version.sh` closing hints
**Verified by**: none found; parts are inaccurate, see section 9

### FR-REL-025: Package identities and platform coverage
THE release SHALL publish these names: crates `scrape-core`, `scrape-cli` (binary `scrape`); PyPI `fast-scrape` (import `scrape_rs`, `requires-python >=3.11`); npm `@fast-scrape/node`, its eight `@fast-scrape/node-<platform>` packages and `@fast-scrape/wasm`. Every platform package SHALL exist on npm with its trusted publisher before a tag is pushed.
**Priority**: must
**Source**: `crates/scrape-node/package.json`, `CONTRIBUTING.md`
**Verified by**: `release.yml` assertions in FR-REL-005 and FR-REL-009

### FR-REL-027: Pre-release publishing
WHEN the version contains `-` THE workflow SHALL publish every npm package with `--tag next` (otherwise `latest`) and mark the GitHub release as a pre-release, deciding from the version and not from the ref name.
**Priority**: must
**Source**: `.github/workflows/release.yml` (`validate`)
**Verified by**: `accept_release.rs`

### FR-REL-028: CI gate on the tagged commit
WHEN a tag is released THE `ci-passed` job (permission `actions: read` only) SHALL wait for the CI push run on `main` of the tagged commit and SHALL fail if no such run appears within 5 minutes, if it does not conclude `success`, or if any of its jobs other than the semver signal did not conclude `success` (skipped included). Every publishing job SHALL need `ci-passed`.
**Priority**: must
**Source**: `.github/workflows/release.yml`
**Verified by**: the gate script run by hand against real CI runs; no workflow dry run

## 4. Non-Functional Requirements

### NFR-SEC-REL-001: No long-lived publishing credentials
crates.io, PyPI and npm use OIDC trusted publishing; the publish jobs run in GitHub environments `crates-io`, `npm` and `pypi` and build nothing. Source: `release.yml`. (CONTRIBUTING contradicts, see section 9.)

### NFR-SEC-REL-002: Provenance
npm packages are published with `--provenance`; CLI archives carry a build provenance attestation (`gh attestation verify`). Source: `release.yml`.

### NFR-SEC-REL-003: Pinned actions
Every action SHA-pinned. Source: `release.yml`.

### NFR-REL-REL-001: Re-runnable releases
Idempotent publication in every channel (`ignore-unpublished-changes`, `skip-existing`, `scripts/npm-publish-once.sh`). Source: `release.yml`; CHANGELOG #336.

### NFR-REL-REL-002: Artifact consistency
One tag, one version across Cargo, npm main and platform packages, WASM, loader literal. Source: FR-REL-002, 009, 017.

### NFR-PERF-REL-001: Bundle budget
CI SHALL warn (FR-CI-013) when the WASM bundle exceeds 1,441,792 bytes; `analyze-size.sh` fails above it.

### NFR-POR-REL-001: Platform matrix
CLI 5 platforms; wheels 5 platforms x 2 ABIs; Node 6 packages; WASM single target. Source: `release.yml`.

### NFR-COM-REL-001: Semver
CHANGELOG states adherence to Semantic Versioning; pre-1.0, breaking changes are shipped in `0.x` bumps and recorded as "Breaking Changes". `cargo-semver-checks` signal on PRs ([[../build-ci/spec#FR-CI-015]]).

### NFR-MNT-REL-001: Release timeouts
Jobs declare timeouts of 10 to 45 minutes except `validate`, `build-python-sdist`, `release-success`. Source: `release.yml`.

## 5. Data Model

| Artifact | Name pattern | Origin |
|----------|--------------|--------|
| Version source | `[workspace.package].version` = `0.4.0` | `Cargo.toml` |
| Internal pins | `scrape-core = { version = "0.4.0" }` | `Cargo.toml` `[workspace.dependencies]` |
| Node manifests | `package.json` + `npm/<platform>/package.json` | `crates/scrape-node` |
| WASM manifest | `crates/scrape-wasm/package.json` (name `@fast-scrape/wasm`) | version bumped by script, `pkg/package.json` generated at publish |
| CLI archives | `scrape-<platform>.tar.gz|zip` | `build-cli` |
| Wheels | `*-cp311-abi3-*.whl`, `*-cp315-abi3.abi3t-*.whl`, sdist `.tar.gz` | `build-python` |
| Node binary | `scrape-rs.<platform>.node` | `build-node` |
| Release notes | `RELEASE_NOTES.md` (generated, not committed) | git-cliff |
| Changelog | `CHANGELOG.md` Keep a Changelog | hand-written |

## 6. Edge Cases and Error Handling

| Case | Behavior | Source |
|------|----------|--------|
| Tag/Cargo mismatch | `validate` fails; no build or publish job runs | `release.yml` |
| Package already on registry | Skipped (crates `ignore-unpublished-changes`, PyPI `skip-existing`, npm `scripts/npm-publish-once.sh`) | `release.yml` |
| Missing platform `.node` artifact | `cp` fails, job stops before any npm publish | `release.yml` |
| Wheel count wrong | assertion step fails | `release.yml` |
| `jq` missing during bump | optionalDependencies not updated, warning only; `package.json` falls back to sed for `version` | `bump-version.sh` |
| Loader has no matching literal | bump exits 1 | `update_node_loader` |
| uv/pnpm lock refresh fails | silently ignored (`|| true`), message still printed | `update_lockfiles` |
| Pre-release tag (`-rc.1`) | GitHub release flagged prerelease; npm publish has no `--tag` | `release.yml` |
| First release (no previous tag) | `git cliff --unreleased` | `release.yml` |
| Crates published, other job fails | crates.io is not rolled back; rerun completes remaining channels | `release.yml` structure |
| WASM over 1,441,792 bytes | warning only | `ci.yml` |
| Tag on a commit whose CI run failed, skipped jobs or is missing | `ci-passed` fails, nothing is published | `release.yml` |
| Dry-run bump | prints "Would update" lines, writes nothing | `bump-version.sh` |

## 7. Success Criteria

- SC-REL-001: After tagging, all five packages for `X.Y.Z` exist on crates.io (2 crates), PyPI, npm (8 packages), and a GitHub Release with CLI archives and wheels.
- SC-REL-002: Re-running a failed release yields the same final state without duplicate-publish errors.
- SC-REL-003: `bump-version.sh` leaves `Cargo.toml`, Node and WASM manifests at one version; `release.yml` consistency asserts pass.
- SC-REL-004: `CHANGELOG.md` `[Unreleased]` lists every breaking change with a PR link.

## 8. Agent Boundaries

**Always**: run `scripts/bump-version.sh --dry-run` first; update `CHANGELOG.md` under `[Unreleased]`; keep release tool pins in sync with `.config/mise/config.toml`; delegate edits of `CONTRIBUTING.md`, `README`s and the book to the tech-writer agent.
**Ask first**: pushing any `v*.*.*` tag; changing registry names, platform lists or the OIDC environments; adding or removing a published package; raising MSRV.
**Never**: publish with stored tokens; add unpinned actions; edit release workflows to skip `validate`; run publishing commands locally; tag without the bump commit.

## 9. Open Questions

> [!question] No CI-green requirement on the tagged commit
> Publication waits for every build job, but the workflow does not require CI to have passed for the tag.

> [!question] Release assets exclude sdist and Node binaries
> `github-release` downloads `wheels-*` (including the sdist `.tar.gz`) but attaches only `*.whl`, CLI `*.tar.gz` and `*.zip`. The sdist is on PyPI; `.node` files are inside npm packages. Confirm intent.

> [!question] Release does not smoke-test wheels or the CLI binary
> Node packages (`verify-package.sh`, linux-x64-gnu only) and the Linux CLI archives (`smoke-cli`) are executed before publishing. Wheels (including `abi3t` for 3.15t) and the macOS and Windows archives are never executed in the release workflow.

> [!question] `bump-version.sh` side effects
> `cargo update --quiet` upgrades all dependencies, not just workspace versions, so a bump commit can carry unrelated lockfile changes. uv/pnpm failures are swallowed. The script does not touch `SECURITY.md` (supported version table), install snippets in `book/src` and the READMEs, `CHANGELOG.md` headings, or `crates/scrape-py` (version is `dynamic` from Cargo). It also does not verify a clean working tree or branch.

> [!question] Release notes source
> Release body comes from git-cliff over commit history, not from `CHANGELOG.md`, so GitHub Release text and the changelog can diverge.

> [!question] WASM version source
> The bump script updates `crates/scrape-wasm/package.json`, but the published `pkg/package.json` is generated by wasm-pack from the Cargo version; the release workflow never asserts they match.

> [!question] MSRV policy undocumented
> MSRV is 1.100 (raised from 1.88 in a patch-level batch, #321); no written policy states how often or how it may move. `SECURITY.md` and docs name no MSRV guarantee. [NEEDS CLARIFICATION: intended MSRV policy]

> [!question] SECURITY.md contact
> Requires private reporting but gives no address or advisory URL; `CHANGELOG.md` and `SECURITY.md` supported-version row are manual.

> [!question] Packaged crate contents
> `crates/scrape-core/Cargo.toml` `include` lists only `src/**/*`, manifests, README, licenses, yet declares `[[test]]`/`[[bench]]` targets with paths `../../tests` and `../../benches`. Published 0.2.14 exists, so packaging works today; confirm that `cargo package` stays valid.

## 10. See Also

- [[plan]], [[tasks]]
- [[../build-ci/spec]]
- [[../product/SRS]]
- `CHANGELOG.md`, `CONTRIBUTING.md`, `.github/SECURITY.md`
