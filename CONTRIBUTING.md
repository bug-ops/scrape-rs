# Contributing to scrape-rs

Thank you for your interest in contributing to scrape-rs! This document provides guidelines and instructions for contributing.

## Code of Conduct

This project adheres to the [Rust Code of Conduct](https://www.rust-lang.org/policies/code-of-conduct). Please be respectful and constructive in all interactions. We welcome contributors of all experience levels.

## Getting Started

### Prerequisites

- [rustup](https://rustup.rs/) for Rust (MSRV 1.100, see `rust-version` in `Cargo.toml`)
- [mise](https://mise.jdx.dev/) for every other tool and for running tasks (CI uses 2026.12.6)
- Firefox for the WASM browser tests

mise installs the versions pinned in `.config/mise/`: Python 3.12, uv, Node.js 24, pnpm, wasm-pack, mdBook, cargo-nextest, cargo-deny, cargo-llvm-cov, cargo-semver-checks and git-cliff. You do not install them yourself.

### Setup

```bash
# Clone the repository
git clone https://github.com/bug-ops/scrape-rs.git
cd scrape-rs

# Add the Rust toolchains and components the tasks use
rustup toolchain install stable --component clippy,rustfmt,llvm-tools-preview
rustup toolchain install nightly --component rustfmt
rustup toolchain install 1.100
rustup target add wasm32-unknown-unknown

# Trust the project config and install the pinned tools
mise trust
mise install

# Run the Rust tests
mise run test:rust
```

`mise run <task>` puts the pinned tools on `PATH`. To call one of them directly, prefix the command with `mise exec --` or [activate mise](https://mise.jdx.dev/getting-started.html#activate-mise) in your shell.

## Development Workflow

### Branch Naming

- `feat/` - New features
- `fix/` - Bug fixes
- `docs/` - Documentation changes
- `refactor/` - Code refactoring
- `ci/` - CI/CD changes

### Making Changes

1. **Fork** the repository
2. **Create a branch** from `main`
3. **Make your changes** following the style guidelines
4. **Write tests** for new functionality
5. **Run verification** before committing
6. **Submit a PR** with a clear description

### Verification Commands

Run the full set of CI checks before submitting a PR:

```bash
mise run ci
```

While you work, run only the tasks for the part you changed:

| Area | Tasks |
|------|-------|
| Rust | `fmt:check`, `lint:clippy`, `lint:clippy-all`, `test:rust`, `test:rust-all`, `test:cli-minimal`, `test:doc`, `build:cli`, `package`, `bench:build`, `msrv`, `deny` |
| Python bindings | `py:lint`, `py:test` |
| Node.js bindings | `node:lint`, `node:test` |
| WASM bindings | `wasm:lint`, `wasm:build`, `wasm:check-dts`, `wasm:test`, `wasm:test-args` |
| Parser and selector engine | `fuzz` |
| Workflows and Dependabot settings | `zizmor` |
| Documentation | `docs` (mdBook), `docs:links`, `docs:samples` (the book's Rust samples), `docs:api` (rustdoc), `test:doc` |

`mise run semver` compares `scrape-core` with its latest crates.io release. CI runs it on every pull request as a signal that a breaking release is due; it does not block merging.

Build and test tasks run their setup steps first: `py:test` builds the extension, and `node:test` installs dependencies and builds the addon. `mise run fmt` rewrites files to fix formatting. `mise tasks ls` lists every task.

`node:build`, which `node:test` and `ci` run, regenerates `crates/scrape-node/index.js` and `index.d.ts`. Both files are committed, and CI fails if a build changes them, so commit the regenerated files when you change the Node.js bindings.

`wasm:check-dts` checks that the hand-written `crates/scrape-wasm/js/index.d.ts` declares the same exports and members as the built package. Run it after `wasm:build`.

`fuzz` runs every target in `fuzz/fuzz_targets` for 30 seconds each; set `FUZZ_SECONDS` to run longer. It needs the nightly toolchain. New inputs go to `fuzz/corpus`, which git ignores; the committed seeds are in `fuzz/seeds`, and a crashing input is written to `fuzz/artifacts`. In CI the fuzzer output is withheld and only the failing target is named; report a crash through [the security policy](.github/SECURITY.md).

`wasm:test` uses Firefox. Choose another browser with `BROWSER=chrome mise run wasm:test` (or `safari`).

### Other Python and Node.js Versions

CI also tests Python 3.11, 3.13, 3.14 and 3.15, and Node.js 22 and 26. To reproduce one of those jobs, set `MISE_ENV` to `py311`, `py313`, `py314`, `py315`, `node22` or `node26` for both commands:

```bash
MISE_ENV=py311 mise install
MISE_ENV=py311 mise run py:test
```

The same commands with `MISE_ENV=py315t` reproduce the free-threaded Python 3.15t job. That config sets only `UV_PYTHON=3.15t`: mise does not install the interpreter, uv provides it. It pins no tools, so it has no lock file.

### Updating Tool Versions

Dependabot does not update the tools that mise manages. A weekly workflow lists newer releases in its job summary. To update them:

1. Edit the pins in `.config/mise/config*.toml`.
2. Refresh the lock files, one for the default config and one for each environment:
   ```bash
   mise lock --bump
   for env in py311 py313 py314 py315 node22 node26; do
     MISE_ENV=$env mise lock --bump
   done
   ```
3. If you changed wasm-pack or git-cliff, set the same version in `.github/workflows/release.yml`.

To update mise itself, change the version and all five checksums in `.github/actions/setup-mise/action.yml`.

### Documentation and Breaking Changes

The user guide is the mdBook in `book/`; update it with the change it describes. Add an entry under `[Unreleased]` in `CHANGELOG.md` that ends with the pull request number. List a breaking change under `Breaking Changes` and, if users have to change something, add it to the upgrade page for the next release in `book/src/migration/`.

## Code Style

### Rust

- Use `rustfmt` (nightly) for formatting
- Follow [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- Avoid excessive comments; only explain complex logic
- Use `// TODO:` for deferred work
- Doc comments (`///`) required for public API

### Python

- Use `ruff` for linting and formatting
- Follow PEP 8 conventions

### TypeScript/JavaScript

- Use `biome` for linting and formatting

## Architecture

### Workspace Structure

```
crates/
├── scrape-core/    # Pure Rust library (no FFI)
├── scrape-cli/     # Command-line tool
├── scrape-py/      # Python bindings (PyO3)
├── scrape-node/    # Node.js bindings (napi-rs)
└── scrape-wasm/    # WASM bindings (wasm-bindgen)
```

### Key Principles

1. **scrape-core must remain pure Rust** - no FFI, no platform-specific code
2. **API consistency** - identical interface across all bindings
3. **Performance first** - benchmark before/after changes
4. **WASM size budget** - keep the bundle under 1408 KiB (1,441,792 bytes)

## Testing

- **Unit tests** - in the same file as the code (`#[cfg(test)]`)
- **Integration tests** - in `tests/` directory
- **Benchmarks** - use `criterion` in `benches/`

```bash
# Run specific test
mise exec -- cargo nextest run test_name

# Run benchmarks
cargo bench

# Run with coverage (writes lcov.info)
mise run coverage
```

## Pull Request Guidelines

### PR Title

Use conventional commit format:
- `feat: add streaming parser API`
- `fix: handle malformed UTF-8`
- `docs: update Python examples`
- `refactor: simplify arena allocator`

### PR Description

- Summarize changes in 1-3 bullet points
- List affected bindings
- Describe test plan
- Link related issues

### Review Process

1. CI must pass
2. At least one maintainer approval
3. No unresolved conversations
4. Up-to-date with `main`

## Reporting Issues

### Bug Reports

Use the bug report template and include:
- Which binding (Rust/Python/Node/WASM)
- Version number
- Minimal reproduction
- Expected vs actual behavior

### Feature Requests

Use the feature request template and describe:
- Problem you're solving
- Proposed solution
- Alternatives considered

## License

By contributing, you agree that your contributions will be licensed under the same dual MIT/Apache-2.0 license as the project.

## Releasing

This section is for maintainers who need to publish a new release.

### Prerequisites

Every registry is published with OIDC trusted publishing from `.github/workflows/release.yml`. There are no registry tokens to create or store.

| Registry | GitHub environment | Trusted publisher needed for |
|----------|--------------------|------------------------------|
| crates.io | `crates-io` | `scrape-core`, `scrape-cli` |
| npm | `npm` | `@fast-scrape/node`, every `@fast-scrape/node-<platform>` package, `@fast-scrape/wasm` |
| PyPI | `pypi` | `fast-scrape` |

Before you push a tag, check that every platform package named in `optionalDependencies` of `crates/scrape-node/package.json` exists on npm and has its trusted publisher. The three registries are published independently, so a missing package fails the npm publication only, after crates.io and PyPI may already have the release. `@fast-scrape/node-linux-arm64-musl` and `@fast-scrape/node-win32-arm64-msvc` are new and must be created this way before the next release.

### Release Process

1. **Bump version** across all manifests:
   ```bash
   ./scripts/bump-version.sh 0.4.0
   # or for minor/patch:
   ./scripts/bump-version.sh minor
   ./scripts/bump-version.sh patch
   ```

2. **Update CHANGELOG.md**: the file is written by hand. Move the entries under `[Unreleased]` into a section for the new version. To list the commits since the last tag:
   ```bash
   mise exec -- git cliff --unreleased
   ```

3. **Open the release PR** from a branch with the version bump and the changelog, and merge it:
   ```bash
   git switch -c release/v0.4.0
   git commit -am "chore(release): 0.4.0"
   git push -u origin release/v0.4.0
   gh pr create --fill
   ```

4. **Tag the merged commit on `main`** to trigger the release:
   ```bash
   git switch main && git pull
   git tag v0.4.0 <commit of the merged release PR>
   git push origin v0.4.0
   ```

The release builds everything at once, but publishes nothing until the CI run of the tagged commit on `main` has succeeded with no job skipped, apart from "Semver (release signal)", which runs on pull requests only. So tag the release commit: a commit merged by the Dependabot auto-merge workflow has no such run, and CI skips jobs for a change that does not touch their files.

A version with a pre-release part, such as `0.4.0-rc.1`, goes to npm under the `next` tag and is marked as a pre-release on GitHub.

### Dry Run

The release workflow has no dry run: it starts only for a `v*.*.*` tag and publishes. A pull request that changes `crates/scrape-core`, `crates/scrape-py`, `Cargo.lock`, `release.yml` or the wheel workflow runs `.github/workflows/python-wheels.yml`, which builds and tests the wheels without publishing, and CI builds and loads the Node.js addon for `linux-x64-musl`, `linux-arm64-musl` and `win32-arm64-msvc`. `./scripts/bump-version.sh <version> --dry-run` lists the files a version bump would change.

### Post-Release Verification

After the release workflow completes, verify:

- [ ] [crates.io/crates/scrape-core](https://crates.io/crates/scrape-core)
- [ ] [pypi.org/project/fast-scrape](https://pypi.org/project/fast-scrape)
- [ ] [npmjs.com/package/@fast-scrape/node](https://www.npmjs.com/package/@fast-scrape/node)
- [ ] [npmjs.com/package/@fast-scrape/wasm](https://www.npmjs.com/package/@fast-scrape/wasm)
- [ ] GitHub Release created with changelog

### Troubleshooting

**"CI passed on the tagged commit" fails**: nothing has been published. If the CI run failed or was cancelled, re-run it and then the release:
```bash
gh run rerun <ci-run-id> --failed
gh run rerun <release-run-id> --failed
```
The built artifacts are kept for 7 days. A re-run does not help when the tagged commit is not on `main`, has no CI run, or CI skipped jobs for it. The tag has to move to another commit then, and only a maintainer who may bypass the tag ruleset can delete it.

**Version mismatch error**: The tag version must match `Cargo.toml`. Use the bump script to keep them in sync.

**PyPI publish fails**: Check that the `pypi` environment exists in GitHub and that the trusted publisher on PyPI names this repository, `release.yml` and `pypi`.

**npm publish fails**: Check that the package exists and that its trusted publisher on npmjs.com names this repository, `release.yml` and the `npm` environment. After you fix it, re-run the failed jobs: versions that are already published are skipped.

## Questions?

- Open a [Discussion](https://github.com/bug-ops/scrape-rs/discussions)
- Check existing issues and PRs
