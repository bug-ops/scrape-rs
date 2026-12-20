---
tags: [sdd, spec, simd]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[../product/SRS]]", "[[../query/spec]]", "[[../streaming/spec]]", "[[../parallel/spec]]"]
---

# SIMD Byte-Scanning Helpers Specification

## 1. Overview

### Problem

The workspace historically advertised "SIMD-accelerated" parsing and class matching (CHANGELOG.md:258-363, older READMEs). The actual code is a set of byte-scanning and class-token helpers; none implements SIMD intrinsics. Specifications and users need an accurate statement of what the `simd` feature provides.

### Goal

The `simd` feature (`crates/scrape-core/Cargo.toml:44`, `simd = []`, no dependencies) exposes `scrape_core::simd`:

| Group | Functions | Implementation |
|-------|-----------|----------------|
| Byte scanners (`scan.rs`) | `find_tag_start`, `find_tag_end`, `find_attr_delimiter`, `scan_until_any` (1-3 needles) | `memchr` / `memchr2` / `memchr3` |
| Byte scanners, loops | `find_close_tag`, `find_self_close`, `scan_until_any` (4+ needles) | `memchr` in a loop / scalar `iter().position` |
| Substring search (`text.rs`) | `find_text`, `find_text_all`, `count_text`, `contains_text`, `TextFinder` | `memchr::memmem` |
| Class helpers (`whitespace.rs`) | `contains_class`, `split_classes`, `ClassIter` | scalar byte loops (no SIMD) |
| Diagnostics (`mod.rs`) | `simd_impl()` | CPU label only |

Vectorization, where any, is performed inside the `memchr` crate (a non-optional dependency of `scrape-core`, `Cargo.toml:26`). Only the class helpers are consumed internally (see FR-SIMD-014).

### Out of Scope

- Hand-written SIMD, intrinsics, `std::simd`, or runtime dispatch in this repository: none exists. (CLAUDE.md "SIMD dispatch ... separate implementations per architecture" is stale; see Open Questions.)
- Faster parsing or querying: README.md:204, crates/scrape-core/README.md:79 and docs/src/getting-started/installation.md:35 state that `simd` does not speed up parsing or queries.
- WASM SIMD: `hasSimdSupport()` and `--enable-simd` were removed (CHANGELOG #336).

## 2. User Stories

### US-SIMD-001: Scan raw HTML bytes
**AS A** library user processing raw bytes
**I WANT** fast single-purpose scanners for `<`, `>`, `</`, `/>`, quotes
**SO THAT** I can build custom lexers without re-implementing `memchr` plumbing.
- **GIVEN** `b"Hello <span>"` **WHEN** `find_tag_start` is called **THEN** `Some(6)`.

### US-SIMD-002: Search substrings repeatedly
**AS A** user searching the same needle in many buffers
**I WANT** a precompiled `TextFinder`
**SO THAT** needle preprocessing is paid once.
- **GIVEN** `TextFinder::new(b"search")` **WHEN** `find(b"do a search")` **THEN** `Some(5)`.

### US-SIMD-003: Match class tokens without allocation
**AS A** selector/DOM user
**I WANT** exact class-token matching and a zero-allocation iterator
**SO THAT** `has_class` and class selectors avoid `String`/`Vec` allocation.
- **GIVEN** `"container flex-row"` **WHEN** `contains_class(.., "flex")` **THEN** `false`.

### US-SIMD-004: Know what the build uses
**AS A** maintainer or user
**I WANT** a label for the target CPU
**SO THAT** I can log or diagnose the build; understanding it is not a guarantee of vectorization.

## 3. Functional Requirements

Test locations: in-file `#[cfg(test)]` modules under `crates/scrape-core/src/simd/` (compiled only with `--features simd`).

### FR-SIMD-001: Tag start scan
WHEN `find_tag_start(bytes)` is called, THE SYSTEM SHALL return the index of the first `<` or `None`.
**Priority**: must
**Source**: `crates/scrape-core/src/simd/scan.rs` (`find_tag_start`, `memchr`)
**Verified by**: `scan.rs::tests::test_find_tag_start_{at_beginning,in_middle,not_found,empty,multiple}`, `parity::parity_find_tag_start`

### FR-SIMD-002: Tag end scan
WHEN `find_tag_end(bytes)` is called, THE SYSTEM SHALL return the index of the first `>` or `None`.
**Priority**: must
**Source**: `scan.rs` (`find_tag_end`)
**Verified by**: `scan.rs::tests::test_find_tag_end_*`, `parity_find_tag_end`

### FR-SIMD-003: Multi-needle scan
WHEN `scan_until_any(bytes, needles)` is called, THE SYSTEM SHALL return the first index of any needle byte: `None` for an empty set, `memchr`/`memchr2`/`memchr3` for 1/2/3 needles, and a scalar `position` loop for 4 or more.
**Priority**: must
**Source**: `scan.rs:scan_until_any`
**Verified by**: `scan.rs::tests::test_scan_until_any_{single,two,three,many,not_found,empty_needles,empty_haystack}`

### FR-SIMD-004: Attribute delimiter scan
WHEN `find_attr_delimiter(bytes)` is called, THE SYSTEM SHALL return the first index of `"`, `'` or `>`.
**Priority**: should
**Source**: `scan.rs:find_attr_delimiter` (`memchr3`)
**Verified by**: `scan.rs::tests::test_find_attr_delimiter_*`

### FR-SIMD-005: Close-tag scan
WHEN `find_close_tag(bytes)` is called, THE SYSTEM SHALL return the first index of the two-byte sequence `</`, skipping `<` not followed by `/`, or `None`; a trailing lone `<` yields `None`.
**Priority**: must
**Source**: `scan.rs:find_close_tag` (loop over `memchr(b'<')`)
**Verified by**: `scan.rs::tests::test_find_close_tag_*`, `parity_find_close_tag`

### FR-SIMD-006: Self-close scan
WHEN `find_self_close(bytes)` is called, THE SYSTEM SHALL return the first index of `/>` or `None`.
**Priority**: should
**Source**: `scan.rs:find_self_close`
**Verified by**: `scan.rs::tests::test_find_self_close_*`, `parity_find_self_close`

### FR-SIMD-007: Substring search
WHEN `find_text(haystack, needle)` is called, THE SYSTEM SHALL return the first match index (leftmost); an empty needle SHALL match at `Some(0)`, including in an empty haystack.
**Priority**: must
**Source**: `crates/scrape-core/src/simd/text.rs:find_text` (`memmem::find`)
**Verified by**: `text.rs::tests::test_find_text_*`, `parity::parity_find_text`

### FR-SIMD-008: All matches
WHEN `find_text_all` is called, THE SYSTEM SHALL return a `memmem::FindIter` of non-overlapping match positions in ascending order (`"aaaa"`/`"aa"` gives `[0, 2]`).
**Priority**: should
**Source**: `text.rs:find_text_all`
**Verified by**: `text.rs::tests::test_find_text_all_{multiple,none,overlapping}`

### FR-SIMD-009: Count and contains
WHEN `count_text` or `contains_text` is called, THE SYSTEM SHALL return the number of non-overlapping matches, respectively whether at least one match exists.
**Priority**: should
**Source**: `text.rs:count_text`, `contains_text`
**Verified by**: `text.rs::tests::test_count_text_*`, `test_contains_text_*`, `parity_contains_text`

### FR-SIMD-010: Reusable finder
WHEN `TextFinder::new(needle)` is built, THE SYSTEM SHALL borrow the needle (`'n`) and provide `find`, `contains`, `find_iter`, `count` over any haystack with results identical to the free functions.
**Priority**: should
**Source**: `text.rs:TextFinder`
**Verified by**: `text.rs::tests::test_text_finder_{find,contains,find_iter,count}`

### FR-SIMD-011: Class token match
WHEN `contains_class(class_attr, target)` is called, THE SYSTEM SHALL return true iff some ASCII-whitespace-delimited token equals `target` exactly (case-sensitive); empty `class_attr` or empty `target` SHALL return false; ASCII whitespace is space, tab, LF, FF, CR (`u8::is_ascii_whitespace`; vertical tab is not whitespace).
**Priority**: must
**Source**: `crates/scrape-core/src/simd/whitespace.rs:contains_class`, `is_whitespace`
**Verified by**: `whitespace.rs::tests::test_contains_class_*` (17 cases), `parity::parity_contains_class` (vs `split_ascii_whitespace().any`)

### FR-SIMD-012: Class token iteration
WHEN `split_classes(class_attr)` is called, THE SYSTEM SHALL return a `ClassIter` yielding `&str` tokens in order without allocation, skipping leading, trailing and repeated ASCII whitespace; the iterator SHALL be fused (`FusedIterator`).
**Priority**: must
**Source**: `whitespace.rs:split_classes`, `ClassIter::next`
**Verified by**: `whitespace.rs::tests::test_split_classes_*`, `test_class_iter_is_fused`, `parity_split_classes`

### FR-SIMD-013: Linear-time class scanning
WHEN a class attribute has many tokens, THE SYSTEM SHALL scan it in time linear in its length (one forward pass, no per-token rescans).
**Priority**: must
**Source**: `whitespace.rs:find_next_whitespace`, `ClassIter::next`
**Verified by**: `whitespace.rs::tests::test_many_tokens_are_scanned_in_linear_time` (1,000,000 tokens, wall-clock bound 20 s)

### FR-SIMD-014: Internal consumers
WHERE the `simd` feature is enabled, THE SYSTEM SHALL use `simd::contains_class` for `Tag::has_class`, the child-class filter in `Tag`, and `query/filter.rs` class-requirement matching; otherwise it SHALL use `split_ascii_whitespace().any(..)` with the same semantics.
**Priority**: must
**Source**: `crates/scrape-core/src/tag.rs:191,794`, `crates/scrape-core/src/query/filter.rs:195`
**Verified by**: `tests/acceptance_274.rs::test_class_tokens_split_on_ascii_whitespace_only`, `test_class_tokens_non_ascii_whitespace_is_part_of_the_token` (run under both feature sets in CI)

### FR-SIMD-015: CPU label
WHEN `simd_impl()` is called, THE SYSTEM SHALL return a static string: x86_64 -> `"x86_64/AVX2"`, `"x86_64/SSE4.2"` or `"x86_64/SSE2"` by runtime detection; aarch64 -> `"aarch64/NEON"`; wasm32 -> `"wasm32/SIMD128"` if compiled with `simd128` else `"wasm32/scalar"`; other -> `"scalar"`. The value SHALL be informational only and does not describe what `memchr` selects.
**Priority**: could
**Source**: `crates/scrape-core/src/simd/mod.rs:simd_impl`
**Verified by**: `mod.rs::tests::test_simd_impl_returns_string` (asserts non-empty only)

### FR-SIMD-016: Feature gating
WHERE the `simd` feature is disabled, THE SYSTEM SHALL not compile `scrape_core::simd`; enabling it adds no dependencies.
**Priority**: must
**Source**: `crates/scrape-core/src/lib.rs:83-84`, `Cargo.toml:44`
**Verified by**: CI default vs all-features builds; no dedicated test

### FR-SIMD-017: Parity with scalar reference
THE SYSTEM SHALL return results identical to naive scalar implementations for the fixed corpora in the parity modules.
**Priority**: should
**Source**: `scan.rs::tests::parity`, `text.rs::tests::parity`, `whitespace.rs::tests::parity`
**Verified by**: those modules (13 fixed byte cases, 10x12 class cases; no randomized/property tests)

## 4. Non-Functional Requirements

### NFR-PERF-SIMD-001: No speed-up claim
Documentation SHALL NOT claim parsing or selector speed-ups from `simd`. Verified in README.md:204, crates/scrape-core/README.md:79, docs installation.md:35 (corrected by #333/#336). `benches/simd.rs` still labels baselines "simd" vs "scalar" although the "simd" side is `memchr`/scalar loops.

### NFR-PERF-SIMD-002: Allocation-free class helpers
`contains_class` and `split_classes` SHALL NOT allocate (FR-SIMD-011/012).

### NFR-SEC-SIMD-001: Memory safety
No `unsafe` in the module (workspace `unsafe_code = "deny"`); all indexing is bounds-checked (`find_close_tag`/`find_self_close` guard `pos + 1 < len`).

### NFR-REL-SIMD-001: Panic freedom
No function panics on any input including empty slices and needles.

### NFR-COM-SIMD-001: Semantic parity across feature sets
`Tag::has_class` and class filtering SHALL give identical results with and without `simd` (ASCII-whitespace token equality).

### NFR-MNT-SIMD-001: Honest documentation
Module docs SHALL describe `memchr` delegation and scalar class helpers (#336).

### NFR-POR-SIMD-001: Portability
All code is portable Rust; `simd_impl` is the only `cfg(target_arch)` code; WASM bindings do not enable the feature (Python/Node.js do: `crates/scrape-py/Cargo.toml:20`, `crates/scrape-node/Cargo.toml:18`).

### NFR-USE-SIMD-001: Runnable examples
Doc examples SHALL execute their assertions. Currently they do not; see Open Questions.

## 5. Data Model

| Type | Kind | Notes |
|------|------|-------|
| `TextFinder<'n>` | struct | wraps `memchr::memmem::Finder<'n>` |
| `ClassIter<'a>` | struct, `Debug + Clone + Iterator<Item=&'a str> + FusedIterator` | holds `remaining: &'a str` |
| `memmem::FindIter<'h,'n>` | re-exposed `memchr` type | returned by `find_text_all`, `TextFinder::find_iter` (leaks `memchr` into the public API) |

All other items are free functions on `&[u8]` / `&str`.

## 6. Edge Cases and Error Handling

| Case | Behavior | Evidence |
|------|----------|----------|
| Empty haystack, any scan | `None` | `test_find_tag_start_empty`, `test_scan_until_any_empty_haystack` |
| Empty needle set | `None` | `test_scan_until_any_empty_needles` |
| 4+ needles | scalar loop | `test_scan_until_any_many` |
| Empty text needle | `Some(0)` | `test_find_text_empty_needle`, `test_find_text_both_empty` |
| Overlapping text matches | `find_text_all`/`count_text` non-overlapping | `test_find_text_all_overlapping` |
| Lone trailing `<` / `/` | `None` for close/self-close | code guard; no dedicated test |
| Class attr whitespace only / empty target | `false` / empty iterator | `test_contains_class_whitespace_only`, `test_split_classes_whitespace_only` |
| Vertical tab or non-ASCII space in class attr | part of the token | code (`is_ascii_whitespace`); `acceptance_274.rs` |
| 1M tokens | linear time | `test_many_tokens_are_scanned_in_linear_time` |
| Invalid UTF-8 | N/A for bytes API; `&str` helpers take valid UTF-8 | type system |

## 7. Success Criteria

- SC-SIMD-001: Every public function agrees with a scalar reference on the parity corpora.
- SC-SIMD-002: `Tag::has_class` returns identical results with and without the `simd` feature.
- SC-SIMD-003: No documentation in the repository claims SIMD parsing or selector acceleration.
- SC-SIMD-004: `cargo nextest run -p scrape-core --features simd` passes the module tests.

## 8. Agent Boundaries

**Always**: describe helpers as `memchr`-based or scalar; keep scalar-reference parity tests; keep class semantics identical across feature sets.
**Ask first**: adding real SIMD or `std::simd` code; adding `unsafe`; changing the public `memchr` types in signatures; making the feature gate enable parser/selector paths.
**Never**: reintroduce speed-up claims without benchmarks; add intrinsics without runtime-detection and tests per architecture; edit source while only reverse-engineering specs.

## 9. Open Questions

> [!question] Doc-test examples never run their assertions
> Every doc example is wrapped as `# #[cfg(feature = "simd")] # fn example() { ... # }` and `example` is never called, so rustdoc only compiles it (and only with the feature). The documented outputs are not verified. Severity: low-medium (docs may drift unnoticed). Files: all of `scan.rs`, `text.rs`, `whitespace.rs`, `mod.rs` doc blocks.

> [!question] `simd/mod.rs` doc says the engine does not call the helpers
> `mod.rs` module docs: "The HTML parser and the selector engine do not call these helpers". Code: `tag.rs:191,794` and `query/filter.rs:195` call `contains_class` when the feature is on. Severity: low (doc/code mismatch).

> [!question] CLAUDE.md and CHANGELOG still describe real SIMD
> CLAUDE.md ("Platform-specific SIMD fast paths", "SIMD dispatch ... `#[cfg(target_feature = ...)]`", feature table "SIMD byte scanning (SSE4.2, AVX2, NEON, WASM SIMD128)") and CHANGELOG.md:305, 361, 438 (historical entries) claim hardware SIMD; `.claude/rules/continuous-improvement.md` lists `simd/scan.rs` as "SIMD dispatch" critical path and says SIMD paths are exercised on x86_64/NEON. The code has no such dispatch. Severity: low-medium (misleading project docs).

> [!question] `simd_impl()` is misleading
> It names AVX2/NEON/SIMD128 based on CPU detection although the only vector code is inside `memchr` and the label does not reflect it; on aarch64 it returns `"aarch64/NEON"` unconditionally. Its test asserts non-empty only. Severity: low. [NEEDS CLARIFICATION: keep, rename, or remove?]

> [!question] Benchmarks compare memchr against scalar under a "simd" label
> `benches/simd.rs` group IDs `simd`/`scalar`; `contains_class` "simd" vs `split_whitespace` baseline measures a scalar loop against another scalar loop. Severity: low.

> [!question] `memchr` is a non-optional dependency
> `Cargo.toml:26`: `memchr.workspace = true` is unconditional, while the `simd` feature only gates the module (`simd = []`). Grep shows `memchr` is referenced only under `src/simd/`, so default builds compile an unused direct dependency (it may still arrive transitively via html5ever). Suggested fix: `memchr = { optional = true }` and `simd = ["dep:memchr"]`. Severity: low.

> [!question] Wall-clock bound in a unit test
> `test_many_tokens_are_scanned_in_linear_time` asserts under 20 s, which would not catch a quadratic regression on fast hardware at 1M tokens only if quadratic exceeds 20 s; rely on count assertions. Severity: low.

## 10. See Also

[[plan]] · [[tasks]] · [[../query/spec]] (class selectors, `has_class`) · [[../streaming/spec]] · [[../parallel/spec]] · `crates/scrape-core/benches/simd.rs` · `CHANGELOG.md` #333, #336
