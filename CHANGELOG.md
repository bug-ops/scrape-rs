# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Security

- Limit attributes per tag and extra nodes in HTML parsing, in all bindings, and stop parsing as soon as a limit is passed (#474)
- Parse time no longer grows with the number of distinct tag names (#474)
- Query time no longer grows with the square of the element count for selectors with combinators, outside `:has()` and `of S` (#474)
- CLI escapes control characters from page content, names and errors on a terminal (#474)
- CLI formats one match at a time, so memory no longer grows with the total size of nested matches (#474)

### Added

- `SoupConfig::max_attributes` and `max_extra_nodes`, with `ParseError::TooManyAttributes` and `TooManyNodes` (#474)

### Fixed

- U+FEFF inside a document is kept (#474)

### Breaking Changes

- HTML with more than 1024 attributes on a tag or 100000 extra nodes is rejected by default; `Soup::parse` and `parse_fragment` then return an empty document (#474)
- Selector strings with more than 256 combinators in total, across the whole list, are invalid (#474)
- CLI shows control characters, CR included, in escaped form when writing to a terminal (#474)
- CLI `--strip`/`--separator` with `-o html`, and `--stream` with another `-o`, exit with code 2 instead of 4 (#469)
- Rust `StreamingSoup::on_end_tag` handlers receive `&mut StreamingEndTag` instead of `&str` (#469)
- CLI `--url --xml` exits with code 2 on bytes malformed in the page's encoding, which `text/*` responses used to replace (#469)
- CLI `--url` exits with code 2 on a header charset it cannot decode (#469)
- CLI `--url` decodes a `text/*` page without a declared charset from `meta` or as windows-1252 when it is not valid UTF-8, instead of reading it as UTF-8 (#469)
- Streaming handlers reject combinators and positional pseudo-classes, attribute selectors compare decoded values, and UTF-16 streaming input is an error (#460)
- Node.js and WASM change the message for a stream that is already processing a chunk (#460)
- `<selectedcontent>` is filled with the selected option, which adds to the text of such a `select` (#460)
- `StreamingStats` has a new public `passed_through` field (#460)
- `Namespace` has a new `Xml` variant, selector errors point at the offending token, and CLI `--url` with files exits with code 2 (#460)
- The `simd` feature and module, the `memchr` dependency and unused public items (error, hint and node-type variants) are removed (#452)
- `ParseConfig` is removed in favour of `SoupConfig`, and `ParseError` carries a line instead of `span`, `column` and `span_context` (#452)
- Streaming errors are `Error::Streaming` and `Error::StreamingMemoryLimit`, and streaming memory is limited to 64 MiB by default (#452)
- `NodeKind::attributes` and `Tag::attrs` return the ordered `Attributes` type and `NodeKind::Element` has a `namespace` field (#440)
- `Building` document mutators are private, `parse_batch` and `parse_batch_owned` are removed (use `parse_batch_with_config`), and `Soup::from_file` fails on a parse error (#440)
- Namespaced attributes are keyed by prefix (`xlink:href`), raw text such as `script` is no longer escaped, and `title` ignores SVG titles (#440)
- CLI `-o json` prints `{file, results}` when a file name is shown and one document per input, `-o csv` adds a `file` column, and named output follows `--select` order (#440)
- CLI rejects duplicate `--select` names, `-H` with `--no-filename` and `-i` with extraction options; `-a` skips elements without the attribute (#440)
- Streaming `get_attribute` and `attributes` return decoded values (escape them before inserting as HTML), and `set_attribute` takes unescaped text (#440)
- Python and Node.js selector errors no longer start with `Invalid CSS selector: ` (#440)
- WASM and Node.js throw on arguments and config values of the wrong type or range; WASM Rust signatures take `JsValue` (#440)
- Node.js engines require 22 or later (#440)

### Added

- CLI `--url` detects the encoding from a BOM or `meta` and accepts `--encoding` (#469)
- Streaming pass-through handler in Rust and all bindings (#469)
- Streaming `on_end_tag` / `onEndTag` in Python, Node.js and WASM, with content insertion around the end tag (#469)
- XML parsing: `Soup::parse_xml` behind the `xml` feature, in all bindings, and CLI `--xml` (#460)
- Streaming encoding label, pass-through at the memory limit, and doctype, comment and document-end handlers (#460)
- Byte input for fragment and batch parsing in Rust and all bindings (#460)
- Line editing and history in CLI interactive mode, and `pathlib.Path` in Python `Soup.from_file` (#460)
- Selectors `:has`, `:is`, `:where`, `of S`, form states, `:lang()` and `:-scrape-contains()` (#452)
- Byte input with encoding detection and `text` separator/strip options in Rust, all bindings and the CLI (#452)
- Streaming parser in Python, Node.js and WASM, `--stream` in the CLI, and async parse methods in Node.js (#452)
- musllinux and Windows arm64 Python wheels, linux-arm64-musl and Windows arm64 Node.js addons (#452)
- `Tag::matches` and `matches_compiled` in Rust and all bindings, `Tag::equals` in Node.js and WASM (#440)
- Python `Tag.get` default and `parse_batch` config, WASM `parseBatch` config (#440)

### Changed

- The 10 MiB limit of `--url` counts the body before charset decoding (#469)
- Streaming attribute value selectors build each start tag once for all registrations (#469)
- Parsed documents use less memory, and the CLI writes results as inputs finish (#452)
- The WASM bundle budget is 1,441,792 bytes (#452, #460)
- User documentation moved from `docs/` to `book/` and rewritten as a progressive mdBook; the docs workflow validates links and Rust samples and publishes `book/build` (#343)
- Compiled selectors use the id and class index, `Tag` accessors borrow from the document, and CLI output is buffered (#440)
- Python parsing releases the GIL; `Soup`, `Tag` and `CompiledSelector` are frozen (#440)
- Linux CLI binaries and gnu Node.js addons are built for glibc 2.28; releases publish only after every build succeeds, and CLI archives carry provenance attestations (#440)
- CI tests Node.js 26 instead of 25, moves to pnpm 12, runs zizmor and fuzz targets, and `ureq` is updated to 3.6.1 (#440)

### Fixed

- Document that streaming content changes on an element without an end tag can lose or remove content (#473)
- CLI `--url` and `:url` read the charset of a `Content-Type` header that holds non-ASCII bytes (#473)
- CLI `--interactive` help no longer mentions a URL in builds without the `url` feature (#473)
- CLI `--url` and `:url` decode every content type with the declared charset, no longer truncate the body, and reject unsupported charsets (#469)
- A small streaming `max_memory` no longer leaves nothing to parse with (#469)
- Streaming value selectors match an attribute value that holds a raw NUL byte (#469)
- Attribute lookup on HTML elements ignores name case (#460)
- Text keeps its space after `</body>` when a comment is left out (#460)
- `--stream` reads UTF-8 input as UTF-8 whatever `meta` declares (#460)
- CLI errors for oversized `-j`, `--encoding` with `--explain`, and empty `:-scrape-contains`, and one line per match in interactive listings (#460)
- Node.js `Soup` throws without `new`, and Node.js and WASM `attrs` keep `__proto__` (#460)
- The published `linux-x64-musl` Node.js addon did not load on Alpine (#452)
- The release workflow publishes pre-releases to npm under `next` (#452)
- The serializer no longer drops children of SVG and MathML elements named like void elements (#452)
- Tag navigation iterators borrow only from the document, and parse errors report their line (#452)
- CONTRIBUTING release instructions match the release workflow (#452)
- CLI `--url` and `:url` decode `text/*` responses using the charset in the HTTP `Content-Type` header (#402)
- Release workflow no longer fails the `linux-aarch64` Python wheel build on a cross-linker warning (#340)
- Release workflow builds x86_64 macOS artifacts on `macos-latest` because the `macos-14` runner is no longer available (#341)
- `:nth-child` and `of-type` selectors no longer return wrong results or panic, and `:scope` binds to the queried element (#440)
- Selector errors report their position without repeating the message, and `explain` specificity is correct (#440)
- Attribute order is preserved, deep documents serialize without stack overflow, and streaming attributes are decoded, escaped and matched to the right end tag (#440)
- CLI prints a JSON document for inputs without matches and `-i` loads the given input (#440)
- Python `Tag` is always truthy, and WASM no longer traps on non-string arguments or moves a config on use (#440)
- `cargo test --lib --bins` no longer fails on an unused `assert_cmd` dependency (#440)
- `scrape --url` and `:url` fail with an error when the proxy variable in effect names a SOCKS proxy or cannot be parsed, instead of connecting directly, and do not follow redirects for `NO_PROXY` hosts in that case (#440)
- `-o html` comments can no longer be closed early by a file or selector name (#440)
- The CI gate fails when the change-detection job fails (#440)

### Security

- Release jobs get least-privilege permissions, Dependabot updates wait out a cooldown with narrower auto-merge, and `SECURITY.md` names a private reporting channel (#440)

## [0.3.0] - 2026-12-20

### Breaking Changes

- MSRV is raised from 1.88 to 1.100 and the minimum Python version from 3.10 to 3.11 (#321)
- Removed: `HtmlRewriter`, `RewriterConfig`, `preserve_comments`, `Finished::output`, the `mmap` feature, `ParseWarning`, `ParseResultWithWarnings`, `WarningSeverity`, and WASM `hasSimdSupport()` with the `build:simd` script and `--enable-simd` flag (#321, #333, #336)
- Streaming `on_*` methods and `Soup::parse_with_config`, `parse_fragment_with_config`, `parse_batch_with_config` return `Result`; strict mode rejects malformed input, including a document without `<!DOCTYPE html>` (#321)
- `Error::ParseError`/`Error::parse` become `Error::Parse` and `Error::InvalidSelector`/`Error::invalid_selector` become `Error::Query`; config and error types are `#[non_exhaustive]` (#321, #333)
- `Node` fields, document mutators after build and several `query`/`parser` internals are no longer public (#321)
- Class attributes are split on ASCII whitespace only (#321)
- Python, Node.js and WASM constructors and batch parsing raise on parse errors; Node.js and WASM `textNodes` returns descendants and `childrenByName` ignores ASCII case (#321)
- CLI `-o json` emits objects with `text`, `attrs` and `html` for named selectors and file inputs; `--url` cannot be combined with input files, and with `--select` every positional argument is a file (#321)
- CLI exits with 2 when any input file cannot be read or queried, even if other files matched (#333)

### Added

- Python `abi3` wheels, free-threaded 3.15t (`abi3t`) wheels and Python 3.15 support (#321, #333)
- Non-blocking semver check on pull requests (#321)
- Reverse-engineered specification package under `specs/` (#337)

### Changed

- CI and local tasks run through mise with locked tool versions; `Makefile.toml` (cargo-make) is removed, use `mise run <task>` (#298)
- Lints are tightened: no bare `allow`, no `unsafe`, `unwrap` outside tests is reported (#321)

### Fixed

- Parsing: configured parsing reports parse errors and `max_depth` overflow, fragment and document parsing share the same `max_depth` limit, and a crafted document can no longer overflow the stack (#321, #333, #336)
- Parser keeps non-breaking spaces, spaces next to character references and line breaks in text; fragment roots have no hidden parent; trailing comments are kept with `include_comments`, and a comment before `<html>` no longer becomes the root (#321, #333)
- `<template>` contents are serialized by `to_html()` and `inner_html()` (#336)
- Selectors: the fast path handles escaped, invalid and duplicate IDs, `div.NavBar` matches class names and IDs case-sensitively, and `has_class` is no longer quadratic on large class attributes (#321)
- Streaming keeps text and end-tag handlers across chunks (#321)
- CLI: `--url`, `--timeout`, `-o html` and `:tree` work; `--timeout` is limited to 86400 seconds, an https to http redirect is refused, `max_depth` overflow is reported, a closed stdout pipe no longer fails, and invalid selector errors name the selector and the parser cause (#321, #333, #336)
- Published `@fast-scrape/node` ships its loader and type files; the never-published `linux-arm64-musl` package is no longer listed (#321)
- Type stubs, package names, READMEs, `SECURITY.md` and `simd` module docs match the published packages and code; READMEs no longer claim SIMD speedups (#321, #333, #336)
- `cargo bench -p scrape-core` builds with default features and the comparison bench no longer panics (#336)
- CI: Node.js tests run on Windows, WASM lint checks files, Dependabot auto-merge starts, checks run for CLI, test, bench, fuzz, `rustfmt.toml` and binding-only changes, and `publish-wasm` can be re-run (#321, #333, #336)
- Release stops when an npm platform package is missing or fails to publish (#333)

### Dependencies

- Bump `selectors` 0.41 → 0.44 with the new `Parser` and `matches_selector` signatures, `ureq` 3.4 → 3.6, `napi` 3.14 → 3.15, `lol_html` 3.0.1 → 3.0.2, `clap` and other Rust lockfile dependencies; add `tracing`, remove unused dependencies (#242, #247, #250, #251, #257, #258, #262, #268, #290, #321)
- Bump `serde_json` to 1.0.157 (RUSTSEC-2026-0650 and a related `RawValue` advisory) and replace yanked `pin-project-lite` 0.2.17 (#286)
- Bump `@biomejs/biome`, `@napi-rs/cli` and the `@fast-scrape/node-*` platform packages in the Node.js and WASM packages, and `taiki-e/install-action` in CI (#235, #237, #238, #241, #243, #244, #246, #248, #254, #260, #264, #283, #285, #288, #289, #301, #302, #303)
- Refresh Rust, Node.js (`@biomejs/biome` 2.6, `@napi-rs/cli` 3.12) and Python lockfile dependencies for the release (#338)

## [0.2.14] - 2026-10-21

### Changed

- Replace `is_empty` assertions flagged by clippy `assert_is_empty` in `scrape-core` tests (#226)

### Dependencies

- Bump `rustls` to 0.23.46, `rustls-webpki` to 0.103.16 and `webpki-roots` to 1.0.10 to fix security advisories (#233)
- Bump `selectors` 0.40.0 → 0.41.0, `pyo3` 0.29.2 → 0.30.1, `serde_json` 1.0.151 → 1.0.154 (#224, #223, #232, #231)
- Bump `napi` 3.12.7 → 3.14.2, `napi-build` 2.5.0 → 2.6.0, `napi-derive` 3.6.9 → 3.6.12 (#223, #227)
- Bump `@napi-rs/cli` 3.10.5 → 3.10.8, `@biomejs/biome` 2.5.14 → 2.5.15, `@fast-scrape/node-win32-x64-msvc` 0.2.12 → 0.2.13 (Node.js and WASM packages) (#220, #221, #222, #228)
- Bump `taiki-e/install-action` 2.87.20 → 2.87.29 (CI action) (#225, #229, #230)

## [0.2.13] - 2026-09-30

### Dependencies

- Bump `html5ever` 0.39.0 → 0.40.1 and `markup5ever` 0.39.0 → 0.40.0 together to keep
  `string_cache` versions aligned in the dependency graph

## [0.2.12] - 2026-09-02

### Dependencies

- Bump `napi` 3.12.1 → 3.12.2 (rust-minor group)
- Bump `taiki-e/install-action` 2.85.10 → 2.87.0 (CI action)
- Bump `lewagon/wait-on-check-action` 1.9.0 → 1.9.1 (CI action)
- Bump `@biomejs/biome` 2.5.8 → 2.5.11 (Node.js and WASM packages)

## [0.2.11] - 2026-08-12

### Changed

- Raise minimum supported Node.js version from 18 to 20 for `@fast-scrape/node` and
  `@fast-scrape/wasm` packages

### Dependencies

- Bump `selectors` 0.39.0 → 0.40.0
- Bump `ureq` 3.3 → 3.4
- Bump `clap` 4.6.4 → 4.6.6, `napi-derive` 3.6.1 → 3.6.2, `pyo3` 0.29.0 → 0.29.2
  (rust-minor group)
- Bump `lol_html` 3.0.0 → 3.0.1 (rust-minor group)
- Bump `@napi-rs/cli` 3.8.0 → 3.8.6, `@octokit/core` 7.0.6 → 7.0.7 (Node.js package)
- Bump `@biomejs/biome` 2.5.6 → 2.5.8 (Node.js and WASM packages)
- Bump `ruff` 0.16.0 → 0.16.2, `packaging` 26.2 → 26.3 (Python dev dependencies)
- Bump CI action `taiki-e/install-action` 2 → 2.85.10

## [0.2.10] - 2026-07-29

### Fixed

- Rewrite `if let`/`else` blocks in `DescendantsIter::next`, `find_close_tag`, and
  `find_self_close` using the `?` operator (`clippy::question_mark`, newly enforced
  by an updated Rust toolchain)
- Correct Node.js package name in documentation (`@scrape-rs/scrape` → `@fast-scrape/node`)
  in installation and quick-start guides

### Dependencies

- Bump `scraper` 0.26 → 0.27
- Bump `napi` 3.10.3 → 3.12.0, `napi-derive` 3.5.9 → 3.6.1, `napi-build` 2.3.2 → 2.4.0
  (across several rust-minor group updates)
- Bump `clap` 4.6.1 → 4.6.4, `regex` 1.12.4 → 1.13.1, `serde` 1.0.228 → 1.0.229,
  `serde_json` 1.0.150 → 1.0.151, `thiserror` 2.0.18 → 2.0.19, `syn` 2.0.118 → 3.0.3,
  `anyhow` 1.0.103 → 1.0.104, `memchr` 2.8.2 → 2.8.3
- Bump `@napi-rs/cli` 3.7.2 → 3.7.3, `@emnapi/core` 1.11.2 → 1.11.3,
  `@emnapi/runtime` 1.11.2 → 1.11.3 (Node.js package)
- Bump `@biomejs/biome` 2.5.2 → 2.5.6 (Node.js and WASM packages)
- Bump CI actions: `actions/labeler` 6 → 7, `actions/setup-python` 6 → 7,
  `actions/setup-node` 6 → 7, `lewagon/wait-on-check-action` 1.8.1 → 1.9.0

## [0.2.9] - 2026-07-07

### Fixed

- Bump `crossbeam-epoch` 0.9.18 → 0.9.20 (RUSTSEC-2026-0204: invalid pointer dereference in
  `fmt::Pointer` impl for `Atomic` and `Shared` when the underlying pointer is invalid)
- Bump `anyhow` 1.0.102 → 1.0.103 (RUSTSEC: undefined behavior in `downcast_mut`)
- Bump `memmap2` 0.9.10 → 0.9.11 (RUSTSEC-2026-0186)

### Dependencies

- Bump `lol_html` 2.9.0 → 3.0.0
- Bump `selectors` 0.38.0 → 0.39.0
- Bump `napi` 3.9.1 → 3.10.3, `napi-derive` 3.5.6 → 3.5.9 (across several rust-minor group updates)
- Bump `@napi-rs/cli` 3.6.2 → 3.7.2
- Bump `@emnapi/core` 1.11.0 → 1.11.2, `@emnapi/runtime` 1.11.0 → 1.11.2 (Node.js package)
- Bump `@biomejs/biome` 2.4.16 → 2.5.2 (Node.js and WASM packages)
- Bump CI actions: `actions/checkout` 6 → 7, `actions/cache` 5 → 6,
  `lewagon/wait-on-check-action` 1.7.0 → 1.8.1

## [0.2.8] - 2026-06-13

### Dependencies

- Bump `pyo3` 0.28.3 → 0.29.0
- Bump `memchr` 2.8.0 → 2.8.1 → 2.8.2
- Bump `napi` 3.9.0 → 3.9.1, `napi-sys` 3.2.1 → 3.2.2
- Bump `wasm-bindgen` 0.2.118 → 0.2.125 (and related crates: `wasm-bindgen-futures`, `wasm-bindgen-test`, `web-sys`, `js-sys`)
- Bump `rustls` 0.23.38 → 0.23.40, `rustls-pki-types` 1.14.0 → 1.14.1
- Bump `zerocopy` 0.8.48 → 0.8.52, `zeroize` 1.8.2 → 1.9.0
- Bump `bitflags` 2.11.1 → 2.13.0, `hashbrown` 0.17.0 → 0.17.1
- Bump `regex` 1.12.3 → 1.12.4, `regex-syntax` 0.8.10 → 0.8.11
- Bump `shlex` 1.3.0 → 2.0.1, `smallvec` 1.15.1 → 1.15.2
- Bump misc transitive deps: `autocfg`, `bumpalo`, `cc`, `ctor`, `either`, `http`, `libc`, `log`, `siphasher`, `unicode-segmentation`, `wasip2`
- Bump `@biomejs/biome` (Node.js and WASM packages)
- Bump `@emnapi/core` and `@emnapi/runtime` (Node.js package)
- Bump `codecov/codecov-action` CI action 6 → 7
- Bump Python dev deps: `maturin` 1.13.1 → 1.14.0, `ruff` 0.15.11 → 0.15.17, `packaging` 26.1 → 26.2

## [0.2.7] - 2026-05-26

### Dependencies

- Bump `selectors` 0.36 → 0.38.0 and `cssparser` 0.36 → 0.37.0
- Bump `lol_html` 2.7.2 → 2.9.0
- Bump `napi` 3.8.5 → 3.9.0
- Bump `napi-derive` 3.5.4 → 3.5.6
- Bump `napi-build` 2.3.1 → 2.3.2
- Bump `serde_json` 1.0.149 → 1.0.150
- Bump `assert_cmd` 2.2.1 → 2.2.2
- Bump `@biomejs/biome` (Node.js and WASM packages)

## [0.2.6] - 2026-04-21

### Dependencies

- Bump `selectors` 0.36 → 0.37
- Bump `pyo3` 0.28.2 → 0.28.3
- Bump `rustls-webpki` to 0.103.12
- Bump `@napi-rs/cli` 3.6.1 → 3.6.2
- Bump `@emnapi/runtime` (Node.js and WASM packages)
- Bump `@biomejs/biome` (Node.js and WASM packages)
- Bump `pytest` (Python package)
- Bump CI actions: `lewagon/wait-on-check-action` 1.6.1 → 1.7.0, `actions/upload-pages-artifact` 4 → 5,
  `softprops/action-gh-release` 2 → 3, `pnpm/action-setup` 5 → 6,
  `dependabot/fetch-metadata` 2 → 3, `actions/deploy-pages` 4 → 5,
  `codecov/codecov-action` 5 → 6

## [0.2.5] - 2026-03-17

### Changed

- Replace `markup5ever_rcdom` with a custom `DocBuilderSink` (`html5ever::TreeSink`) that builds
  the internal `Document` directly, eliminating intermediate RcDom allocation and Rc/RefCell overhead

### Dependencies

- Bump `html5ever` 0.38 → 0.39, `markup5ever` 0.38 → 0.39
- Remove `markup5ever_rcdom` (unmaintained, incompatible with markup5ever 0.39)

### Fixed

- `DocBuilderSink`: depth tracking correctly updated after `reparent_children` and `insert_before`
  (foster parenting edge case)
- `DocBuilderSink`: text coalescing in `append_before_sibling` now checks the sibling node itself
  rather than its last child, matching html5ever RcDom semantics
- `DocBuilderSink`: `is_mathml_annotation_xml_integration_point` now respects `ElementFlags`
  instead of unconditionally returning `false`
- `DocBuilderSink`: `create_pi` returns `Phantom` handle instead of creating an empty text node
- Remove redundant `strip = true` from `[tool.maturin]` in `pyproject.toml` (conflicts with
  `maturin develop` in maturin >= 1.12)
- Add `biome.json` to exclude `.d.ts` files from biome linting (biome 2.4.7 internal panic on
  declaration files)

## [0.2.4] - 2026-02-20

### Dependencies

- Bump workspace dependencies (clap, syn, serde, wasm-bindgen, pyo3)

## [0.2.3] - 2026-02-16

### Dependencies

- Bump workspace Rust dependencies (rust-minor group)
- Bump @biomejs/biome in Node.js and WASM packages

## [0.2.2] - 2026-02-03

### Fixed

- Switch CLI from `native-tls` to `rustls` for cross-compilation support (fixes linux-aarch64 build)

## [0.2.1] - 2026-02-03

### Added

- **Phase 18: Streaming & Advanced Performance**
  - Full lol_html streaming integration with constant O(1) memory usage
  - StreamingParser with event-driven architecture for large documents
  - Memory-mapped file support via `mmap` feature
  - Streaming text extraction and element handlers

- **Phase 19: Developer Experience**
  - Enhanced error tracking and diagnostics
  - Improved error messages with source context
  - Better panic handling and recovery

- **Phase 20: Benchmark Infrastructure**
  - Comprehensive benchmark suite with criterion
  - Cross-platform performance comparison tools
  - Memory profiling infrastructure

- **Documentation**
  - mdBook-based documentation site
  - Getting Started guide
  - User Guide with examples
  - API reference documentation

### Changed

- Updated PyO3 to 0.28.0 with `skip_from_py_object` compatibility fix
- Dependabot auto-merge workflow for patch updates

### Fixed

- CI wait-on-check circular dependency issue
- Dependabot workflow auto-approve removal

### Dependencies

- pyo3: 0.27.2 → 0.28.0
- bytes: 1.11.0 → 1.11.1
- clap: 4.5.54 → 4.5.56
- actions/checkout: 4 → 6
- actions/cache: 4 → 5
- actions/upload-pages-artifact: 3 → 4
- @biomejs/biome: updated in Node.js and WASM packages

## [0.2.0] - 2026-01-20

### Added

- **Phase 14: Performance Optimization**
  - SIMD-accelerated class selector matching with automatic platform detection (SSE4.2/AVX2/NEON/SIMD128)
  - TagId enum for efficient HTML5 tag interning (113 tags with O(1) lookup)
  - DocumentIndex for optimized ID and class-based lookups (O(1) ID, O(k) class)
  - Rayon-powered batch parsing via `parse_batch()` for parallel document processing
  - Selector fast-paths for common patterns (tag only, class only, ID only)
  - Query optimization with compiled selector caching and pre-compiled selector support

- **Phase 15: Core Utilities Extraction**
  - New `scrape-core/src/utils.rs` module with shared HTML escaping utilities
  - New `scrape-core/src/serialize.rs` module with centralized HTML serialization
  - `escape_text()` and `escape_attr()` with zero-copy Cow<str> optimization
  - `serialize_node()` and `collect_text()` functions for consistent HTML handling
  - Zero-copy optimization reduces allocations by 50-70% in typical HTML serialization

- **Phase 16: Trait Abstractions and Iterator Extensions**
  - HtmlSerializer trait for unified HTML serialization API on Tag type
  - ElementFilter iterator extensions (.elements()) for element-only iteration
  - 6 new iterator types: ElementChildrenIter, ElementDescendantsIter, ElementAncestorsIter, etc.
  - Simplified binding navigation code by 45% per method across all platforms (Python/Node.js/WASM)
  - Comprehensive benchmark suite validating zero-overhead abstractions

- **Phase 17: Advanced Type Safety with Typestate Patterns**
  - DocumentState sealed trait with three lifecycle states: Building, Queryable, Sealed
  - Compile-time enforced document lifecycle via PhantomData (zero runtime overhead)
  - Type-safe state transitions: Building → Queryable → Sealed
  - NodeType sealed trait preventing external implementations with private module pattern
  - Marker types (ElementMarker, TextMarker, CommentMarker) for enhanced type safety
  - Full backward compatibility via Document type alias (Document = DocumentImpl<Queryable>)

### Changed

- **Breaking Changes (Internal API)**
  - Document is now DocumentImpl<Queryable> with generic state parameter
  - Parser APIs now use DocumentImpl<Building> during construction
  - Public Document type alias maintains backward compatibility
  - New types exported: DocumentImpl, DocumentState, Building, Queryable, Sealed, NodeType, markers

- Performance improvements across all binding libraries (Python/Node.js/WASM)
- Eliminated 308 lines of duplicated code across bindings
- More efficient DOM traversal with cached selector state
- Reduced memory allocations in text extraction and HTML serialization

### Fixed

- Resolved 5 FIXME/TODO markers related to code duplication and unfinished implementations
- Fixed inconsistent text escaping patterns between core and bindings
- Improved consistency in HTML serialization across all platforms

### Security

- Zero unsafe code in Phase 17 implementation
- All sealed traits prevent unintended implementations
- Type-safe state transitions prevent invalid operations at compile time

### Performance

- **Query Performance**: SIMD-accelerated class matching (2-10x improvement on large documents)
- **Memory**: 50-70% reduction in serialization allocations via Cow<str>
- **Parallel**: Batch parsing scales near-linearly with thread count (Rayon)
- **Zero-cost abstractions**: Phase 16-17 traits generate identical code to manual implementations

### Test Coverage

- 1,121 comprehensive tests passing across all platforms
- 506 Rust unit tests + 116 doctests
- 180 Python tests, 201 Node.js tests, 118 WASM tests
- 100% coverage on all new modules (utils.rs, serialize.rs, state.rs, node_type.rs)
- Compile-time type safety verified via sealed traits and typestate patterns

## [0.1.6] - 2026-01-16

### Fixed

- Use `--ignore-scripts` for npm main package publish (platform packages already published in loop)

## [0.1.5] - 2026-01-16

### Fixed

- Fixed `contents: write` permission for npm publish job (napi prepublish needs to create releases)

## [0.1.4] - 2026-01-16

### Fixed

- Fixed npm auth for platform packages publishing (explicit .npmrc setup)

## [0.1.3] - 2026-01-16

### Fixed

- Added `GITHUB_TOKEN` for napi prepublish in npm release workflow

## [0.1.2] - 2026-01-16

### Fixed

- Fixed doctests using private `dom` module path
- Fixed pnpm lockfile compatibility in CI (upgraded to pnpm 10)
- Fixed maturin cross-compilation with `--find-interpreter` flag
- Disabled `linux-arm64-musl` Node.js build temporarily (requires proper cross-compiler)

## [0.1.1] - 2026-01-16

### Added

- **CLI tool** (`scrape-cli`): Command-line HTML extraction tool
  - CSS selector-based extraction with `-s`/`--selector`
  - Multiple output formats: text, JSON, CSV, HTML (`-f`/`--format`)
  - Batch processing with parallel execution via Rayon
  - Named extractions support (`-n`/`--named`)
  - Attribute extraction (`-a`/`--attrs`)
  - HTML fragment output (`--html`)
  - File and stdin input support
- CLI binary builds for 5 platforms in GitHub releases (linux-x64, linux-arm64, darwin-x64, darwin-arm64, windows-x64)

### Changed

- Renamed Python package from `scrape-rs` to `fast-scrape` on PyPI
- Renamed Node.js package from `scrape-rs` to `@fast-scrape/node` on npm
- Renamed WASM package from `@scrape-rs/wasm` to `@fast-scrape/wasm` on npm

### Fixed

- HTML comment escaping in CLI output to prevent injection via filenames

## [0.1.0] - 2026-01-16

### Added

- Core HTML parsing engine based on html5ever for spec-compliant parsing
- Arena-based DOM tree for memory efficiency and cache-friendly traversal
- CSS selector support via `selectors` crate with full CSS3 selector syntax
- SIMD-accelerated byte scanning with memchr (SSE4.2/AVX2 on x86_64, NEON on ARM64)
- Python bindings via PyO3 (PyPI: `scrape-rs`)
- Node.js bindings via napi-rs (npm: `scrape-rs`)
- WASM bindings for browsers (npm: `@scrape-rs/wasm`)
- Cross-platform API consistency across all bindings
- BeautifulSoup-compatible API with `Soup` and `Tag` types
- `find()` and `find_all()` methods for element search
- Attribute access and text extraction utilities
- Parallel processing support via Rayon (native platforms only)
- Comprehensive test suite with shared test cases across bindings
- Fuzzing targets for parser and selector components
- Benchmarks comparing against BeautifulSoup and Cheerio

### Performance

- 10-50x faster than BeautifulSoup for parsing and queries
- Zero-copy DOM navigation
- WASM bundle under 500KB gzipped

[Unreleased]: https://github.com/bug-ops/scrape-rs/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/bug-ops/scrape-rs/compare/v0.2.14...v0.3.0
[0.2.14]: https://github.com/bug-ops/scrape-rs/compare/v0.2.13...v0.2.14
[0.2.13]: https://github.com/bug-ops/scrape-rs/compare/v0.2.12...v0.2.13
[0.2.12]: https://github.com/bug-ops/scrape-rs/compare/v0.2.11...v0.2.12
[0.2.11]: https://github.com/bug-ops/scrape-rs/compare/v0.2.10...v0.2.11
[0.2.10]: https://github.com/bug-ops/scrape-rs/compare/v0.2.9...v0.2.10
[0.2.9]: https://github.com/bug-ops/scrape-rs/compare/v0.2.8...v0.2.9
[0.2.8]: https://github.com/bug-ops/scrape-rs/compare/v0.2.7...v0.2.8
[0.2.7]: https://github.com/bug-ops/scrape-rs/compare/v0.2.6...v0.2.7
[0.2.6]: https://github.com/bug-ops/scrape-rs/compare/v0.2.5...v0.2.6
[0.2.5]: https://github.com/bug-ops/scrape-rs/compare/v0.2.4...v0.2.5
[0.2.4]: https://github.com/bug-ops/scrape-rs/compare/v0.2.3...v0.2.4
[0.2.3]: https://github.com/bug-ops/scrape-rs/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/bug-ops/scrape-rs/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/bug-ops/scrape-rs/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/bug-ops/scrape-rs/compare/v0.1.6...v0.2.0
[0.1.6]: https://github.com/bug-ops/scrape-rs/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/bug-ops/scrape-rs/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/bug-ops/scrape-rs/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/bug-ops/scrape-rs/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/bug-ops/scrape-rs/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/bug-ops/scrape-rs/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/bug-ops/scrape-rs/releases/tag/v0.1.0
