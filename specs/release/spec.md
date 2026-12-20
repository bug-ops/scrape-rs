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
- GIVEN tag `v0.3.0` and workspace version `0.2.14`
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
WHEN a tag matching `v*.*.*` is pushed THE release workflow SHALL start, never cancel an in-progress run of the same ref (`cancel-in-progress: false`), with default permissions `contents: write` and `id-token: write`.
**Priority**: must
**Source**: `.github/workflows/release.yml` (`on`, `concurrency`, `permissions`)
**Verified by**: none found

### FR-REL-002: Tag and manifest agreement
WHEN `validate` runs THE workflow SHALL derive `version` by stripping `v` from `github.ref_name`, read the first `version = ` line of `Cargo.toml`, and fail when they differ; downstream jobs SHALL consume `needs.validate.outputs.version`.
**Priority**: must
**Source**: `release.yml` job `validate`
**Verified by**: none found

### FR-REL-003: crates.io publication through OIDC
WHEN `validate` succeeded THE workflow SHALL run `cargo test -p scrape-core --all-features`, `cargo test -p scrape-cli`, clippy with `-D warnings` for both, obtain a token through `rust-lang/crates-io-auth-action` and publish with `katyo/publish-crates` (`ignore-unpublished-changes: true`, `publish-delay: 10000`). Only `scrape-core` and `scrape-cli` have `publish = true`; the workspace default and the binding crates are `publish = false`.
**Priority**: must
**Source**: `release.yml` job `publish-crates`; `Cargo.toml` (`publish = false`); `crates/scrape-core/Cargo.toml`, `crates/scrape-cli/Cargo.toml` (`publish = true`)
**Verified by**: none found

### FR-REL-004: CLI binaries for five platforms
WHEN `validate` succeeded THE workflow SHALL build `scrape` in release mode for linux-x86_64, linux-aarch64 (cross linker `aarch64-linux-gnu-gcc`), darwin-x86_64 (macos-14), darwin-aarch64, windows-x86_64 and archive as `scrape-<name>.tar.gz` (unix) or `.zip` (windows), retention 7 days.
**Priority**: must
**Source**: `release.yml` job `build-cli`
**Verified by**: none found (no smoke run of the built binary)

### FR-REL-005: Python wheels, two stable ABIs per platform
WHEN `validate` succeeded THE workflow SHALL, for each of linux-x86_64, linux-aarch64, macos-x86_64, macos-aarch64, windows-x86_64, build one `abi3` wheel (`cp311-abi3`) and one free-threaded `abi3t` wheel (`cp315-abi3.abi3t`) with maturin and SHALL fail if the output does not contain exactly one of each.
**Priority**: must
**Source**: `release.yml` job `build-python` (step "Assert one wheel per stable ABI"); `crates/scrape-py/pyproject.toml`
**Verified by**: the assertion step itself

### FR-REL-006: Python sdist
WHEN `validate` succeeded THE workflow SHALL build an sdist with `maturin sdist -m crates/scrape-py/Cargo.toml`.
**Priority**: must
**Source**: `release.yml` job `build-python-sdist`
**Verified by**: none found

### FR-REL-007: PyPI trusted publishing
WHEN all wheels and the sdist are built THE workflow SHALL download every `wheels-*` artifact into `dist/` and publish with `pypa/gh-action-pypi-publish` using OIDC in environment `pypi`, `skip-existing: true`.
**Priority**: must
**Source**: `release.yml` job `publish-pypi`
**Verified by**: none found

### FR-REL-008: Node.js native builds for six platforms
WHEN `validate` succeeded THE workflow SHALL build `scrape-node` for linux-x64-gnu, linux-x64-musl, linux-arm64-gnu, darwin-x64, darwin-arm64, win32-x64-msvc with `pnpm run build --target <triple>` and upload `crates/scrape-node/*.node`.
**Priority**: must
**Source**: `release.yml` job `build-node`
**Verified by**: none found

### FR-REL-009: npm platform-package consistency
WHEN `publish-npm` prepares packages THE workflow SHALL assert that the main package version equals the tag version and that, for every `optionalDependencies` entry, the platform manifest name, version and pinned dependency version all equal the tag version, then copy `scrape-rs.<platform>.node` into `npm/<platform>/`.
**Priority**: must
**Source**: `release.yml` job `publish-npm` step "Prepare platform packages"; `crates/scrape-node/package.json`, `crates/scrape-node/npm/*/package.json`
**Verified by**: the node assertions inside the step

### FR-REL-010: Package verification before publishing
WHEN platform packages are prepared THE workflow SHALL run `scripts/verify-package.sh linux-x64-gnu <dir>`, which packs the main and platform tarballs, requires `index.js`, `index.d.ts`, `package.json` and the `.node` file in them, installs both offline into an empty consumer (unreachable registry), loads via `require` and ESM `import`, and asserts `new Soup("<p>x</p>").find("p").text === "x"`; the same tarballs SHALL be published.
**Priority**: must
**Source**: `crates/scrape-node/scripts/verify-package.sh`; `release.yml`
**Verified by**: the script (self-checking); CHANGELOG #321 "ships its loader and type files"

### FR-REL-011: Idempotent ordered npm publication
WHEN publishing to npm THE workflow SHALL publish `@fast-scrape/node-linux-x64-gnu`, then every other platform package, then `@fast-scrape/node` last, each with `--access public --provenance`, skipping a name@version that `npm view` already reports and stopping on any other failure before the main package.
**Priority**: must
**Source**: `release.yml` step "Publish packages" (`publish_once`)
**Verified by**: none found; CHANGELOG #333 "Release stops when an npm platform package is missing or fails to publish"

### FR-REL-012: WASM package publication
WHEN `validate` succeeded THE workflow SHALL build `wasm-pack build crates/scrape-wasm --target web --release --scope fast-scrape` with wasm-pack 0.15.1, force the package name `@fast-scrape/wasm`, print the `.wasm` size (warn above 512000 bytes, never fail) and publish with provenance via the same idempotent `publish_once`.
**Priority**: must
**Source**: `release.yml` job `publish-wasm`
**Verified by**: none found

### FR-REL-013: GitHub Release
WHEN `publish-crates`, `publish-pypi`, `publish-npm`, `publish-wasm` and `build-cli` succeeded THE workflow SHALL generate notes with `git cliff --latest --strip header` (or `--unreleased` when no previous tag), append install snippets for Cargo, pip, npm, WASM and registry links, and create a GitHub Release named `Release vX.Y.Z` with `release-artifacts/python/*.whl`, `cli/*.tar.gz` and `cli/*.zip`, marking it prerelease when the ref contains `alpha`, `beta` or `rc`.
**Priority**: must
**Source**: `release.yml` job `github-release`
**Verified by**: none found

### FR-REL-014: Aggregated result
WHEN the workflow ends THE `release-success` job SHALL fail unless `publish-crates`, `publish-pypi`, `publish-npm`, `publish-wasm`, `build-cli` and `github-release` all concluded `success`.
**Priority**: should
**Source**: `release.yml` job `release-success`
**Verified by**: none found

### FR-REL-015: Pinned release tooling
WHEN release jobs install tools THE workflow SHALL pin actions by SHA, wasm-pack `0.15.1`, pnpm `10.34.10`, git-cliff `2.14.2` and Node 24, mirroring the mise pins (CONTRIBUTING requires manual sync).
**Priority**: should
**Source**: `release.yml`; `.config/mise/config.toml` header comment
**Verified by**: none found

### FR-REL-016: Version bump script
WHEN `./scripts/bump-version.sh <version|major|minor|patch> [--dry-run]` runs THE script SHALL read the first `version = ` of the root `Cargo.toml`, compute or accept the new version, validate it against a semver regex (optional pre-release and build metadata), and exit 1 on a missing argument or invalid version.
**Priority**: must
**Source**: `scripts/bump-version.sh` (`get_current_version`, `calculate_version`, `validate_semver`)
**Verified by**: none found; `--dry-run` is the only built-in check

### FR-REL-017: Manifests touched by the bump
WHEN a non-dry run executes THE script SHALL update the root `Cargo.toml` version and the `version = "..."` of the `scrape-core` and `scrape-cli` workspace dependency lines, `crates/scrape-node/package.json` (`version` and every `optionalDependencies` value, requires `jq`), the version literals on `bindingPackageVersion` lines of `crates/scrape-node/index.js` (failing if none replaced), `crates/scrape-wasm/package.json`, and each `crates/scrape-node/npm/*/package.json`.
**Priority**: must
**Source**: `scripts/bump-version.sh` (`update_*` functions, `main`)
**Verified by**: none found

### FR-REL-018: Lock file refresh
WHEN a non-dry run executes THE script SHALL run `cargo update --quiet` and refresh `uv.lock` (`uv lock`) and both `pnpm-lock.yaml` files (`pnpm install --lockfile-only`) when the tools exist, ignoring failures of the uv and pnpm steps.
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
WHEN a vulnerability is reported THE project SHALL follow `.github/SECURITY.md`: private report (no public issue), acknowledgment within 48 hours, assessment within 7 days, resolution targets Critical 7 / High 14 / Medium 30 / Low 90 days, coordinated disclosure via GitHub Security Advisories; supported version `0.2.x`.
**Priority**: should
**Source**: `.github/SECURITY.md`
**Verified by**: none found

### FR-REL-024: Release documentation for maintainers
WHEN a maintainer prepares a release THE documented procedure SHALL be: bump script, update changelog, `chore(release): X.Y.Z` commit, tag `vX.Y.Z`, push with tags, then tick the post-release verification checklist (crates.io, PyPI, npm node, npm wasm, GitHub Release).
**Priority**: should
**Source**: `CONTRIBUTING.md` "Releasing"; `scripts/bump-version.sh` closing hints
**Verified by**: none found; parts are inaccurate, see section 9

### FR-REL-025: Package identities and platform coverage
THE release SHALL publish these names: crates `scrape-core`, `scrape-cli` (binary `scrape`); PyPI `fast-scrape` (import `scrape_rs`, `requires-python >=3.11`); npm `@fast-scrape/node`, `@fast-scrape/node-{darwin-arm64,darwin-x64,linux-arm64-gnu,linux-x64-gnu,linux-x64-musl,win32-x64-msvc}`, `@fast-scrape/wasm`.
**Priority**: must
**Source**: `crates/scrape-py/pyproject.toml`, `crates/scrape-node/package.json`, `crates/scrape-node/npm/*`, `release.yml`
**Verified by**: `release.yml` assertions in FR-REL-005 and FR-REL-009

## 4. Non-Functional Requirements

### NFR-SEC-REL-001: No long-lived publishing credentials
crates.io, PyPI and npm use OIDC trusted publishing; npm and PyPI jobs run in GitHub environments `npm` and `pypi`. Source: `release.yml`. (CONTRIBUTING contradicts, see section 9.)

### NFR-SEC-REL-002: Provenance
npm packages are published with `--provenance`. Source: `release.yml`.

### NFR-SEC-REL-003: Pinned actions
Every action SHA-pinned. Source: `release.yml`.

### NFR-REL-REL-001: Re-runnable releases
Idempotent publication in every channel (`ignore-unpublished-changes`, `skip-existing`, `publish_once`). Source: `release.yml`; CHANGELOG #336.

### NFR-REL-REL-002: Artifact consistency
One tag, one version across Cargo, npm main and platform packages, WASM, loader literal. Source: FR-REL-002, 009, 017.

### NFR-PERF-REL-001: Bundle budget
WASM bundle target 500KB (CONTRIBUTING, release warning). Not enforced.

### NFR-POR-REL-001: Platform matrix
CLI 5 platforms; wheels 5 platforms x 2 ABIs; Node 6 packages; WASM single target. Source: `release.yml`.

### NFR-COM-REL-001: Semver
CHANGELOG states adherence to Semantic Versioning; pre-1.0, breaking changes are shipped in `0.x` bumps and recorded as "Breaking Changes". `cargo-semver-checks` signal on PRs ([[../build-ci/spec#FR-CI-015]]).

### NFR-MNT-REL-001: Release timeouts
Jobs declare timeouts of 10 to 45 minutes except `validate`, `build-python-sdist`, `release-success`. Source: `release.yml`.

## 5. Data Model

| Artifact | Name pattern | Origin |
|----------|--------------|--------|
| Version source | `[workspace.package].version` = `0.2.14` | `Cargo.toml` |
| Internal pins | `scrape-core = { version = "0.2.14" }` | `Cargo.toml` `[workspace.dependencies]` |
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
| Package already on registry | Skipped (crates `ignore-unpublished-changes`, PyPI `skip-existing`, npm `publish_once`) | `release.yml` |
| Missing platform `.node` artifact | `cp` fails, job stops before any npm publish | `release.yml` |
| Wheel count wrong | assertion step fails | `release.yml` |
| `jq` missing during bump | optionalDependencies not updated, warning only; `package.json` falls back to sed for `version` | `bump-version.sh` |
| Loader has no matching literal | bump exits 1 | `update_node_loader` |
| uv/pnpm lock refresh fails | silently ignored (`|| true`), message still printed | `update_lockfiles` |
| Pre-release tag (`-rc.1`) | GitHub release flagged prerelease; npm publish has no `--tag` | `release.yml` |
| First release (no previous tag) | `git cliff --unreleased` | `release.yml` |
| Crates published, other job fails | crates.io is not rolled back; rerun completes remaining channels | `release.yml` structure |
| WASM over 500KB | warning only | `release.yml` |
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

> [!question] CONTRIBUTING "Releasing" is wrong in three places
> (1) Prerequisites list `CARGO_REGISTRY_TOKEN` and `NPM_TOKEN`; `release.yml` uses OIDC for all three registries. (2) "Dry Run" documents `gh workflow run release.yml -f dry_run=true`; the workflow has no `workflow_dispatch` trigger or `dry_run` input. (3) Step 2 says `git cliff --unreleased >> CHANGELOG.md`; no `cliff.toml` exists, so git-cliff uses its built-in conventional-commit template, which does not match the hand-written Keep a Changelog layout. The troubleshooting text also mentions `NPM_TOKEN`.

> [!question] Crates are published before binary builds finish
> `publish-crates` needs only `validate`, so crates.io (irreversible) can publish while `build-python`, `build-node` or `build-cli` later fail. Consider gating publication on all build jobs. Related: no CI-green requirement on the tagged commit.

> [!question] Release assets exclude sdist and Node binaries
> `github-release` downloads `wheels-*` (including the sdist `.tar.gz`) but attaches only `*.whl`, CLI `*.tar.gz` and `*.zip`. The sdist is on PyPI; `.node` files are inside npm packages. Confirm intent.

> [!question] Release does not smoke-test wheels or the CLI binary
> Only Node packages are installed and loaded before publishing (`verify-package.sh`, linux-x64-gnu only). Wheels (including `abi3t` for 3.15t) and CLI archives are never executed in the release workflow.

> [!question] Pre-release handling
> `bump-version.sh` accepts `1.0.0-rc.1`; release marks the GitHub Release prerelease but `npm publish` has no `--tag`, `contains(github.ref, 'rc')` also matches any tag containing those letters, and PyPI normalization of the version is untested.

> [!question] `bump-version.sh` side effects
> `cargo update --quiet` upgrades all dependencies, not just workspace versions, so a bump commit can carry unrelated lockfile changes. uv/pnpm failures are swallowed. The script does not touch `SECURITY.md` (supported version `0.2.x`), `docs/src` install snippets (`scrape-core = "0.2"`), `CHANGELOG.md` headings, or `crates/scrape-py` (version is `dynamic` from Cargo). It also does not verify a clean working tree or branch.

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
