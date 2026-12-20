---
tags: [sdd, plan, simd]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[tasks]]", "[[../product/SRS]]", "[[../query/spec]]"]
---

# SIMD Helpers Implementation Plan

Paths relative to `crates/scrape-core/`.

## Architecture

```mermaid
graph TD
    subgraph simd [scrape_core::simd - feature simd]
        scan[scan.rs byte scanners]
        text[text.rs substring search]
        ws[whitespace.rs class helpers]
        mod[mod.rs simd_impl label]
    end
    memchr[(memchr crate: memchr, memchr2, memchr3, memmem)]
    scan --> memchr
    text --> memchr
    ws -. scalar loops .-> ws
    Tag[tag.rs has_class] -->|feature simd| ws
    Filter[query/filter.rs class filter] -->|feature simd| ws
    Bench[benches/simd.rs] --> simd
    User[External callers] --> simd
```

Parser (`parser/`) and `query/find.rs` do not call `scan` or `text` helpers; only `contains_class` is wired in (FR-SIMD-014).

## Key Design Decisions

| Decision | Reality in code | File |
|----------|-----------------|------|
| Delegate vectorization to `memchr` | All scanners are thin wrappers; no intrinsics, no `unsafe` | `simd/scan.rs`, `simd/text.rs` |
| Scalar class matching | Single pass over bytes, token compared by length then bytes; replaced an earlier approach that rescanned per token (#321 quadratic fix) | `simd/whitespace.rs` |
| `ClassIter` uses `trim_ascii_start` + one `position` | Zero allocation, `FusedIterator` | `simd/whitespace.rs` |
| `scan_until_any` specialises up to 3 needles | 4+ falls back to `iter().position(|b| needles.contains(b))` | `simd/scan.rs` |
| `find_close_tag`/`find_self_close` loop over `memchr` | Handle false positives (`<` not followed by `/`) | `simd/scan.rs` |
| Feature switch only toggles module + internal class matching | `cfg(feature = "simd")` in `tag.rs`, `query/filter.rs`; same semantics otherwise | `tag.rs`, `query/filter.rs` |
| `simd_impl()` is a label | `is_x86_feature_detected!` on x86_64; static strings elsewhere | `simd/mod.rs` |

## Project Structure

```
src/simd/mod.rs          docs, re-exports, simd_impl()
src/simd/scan.rs         find_tag_start/end, scan_until_any, find_attr_delimiter, find_close_tag, find_self_close
src/simd/text.rs         find_text, find_text_all, count_text, contains_text, TextFinder
src/simd/whitespace.rs   contains_class, split_classes, ClassIter
benches/simd.rs          tag/close-tag scanning, class matching, text search, TextFinder reuse, count, split_classes
```

## API Design

Free functions on `&[u8]` returning `Option<usize>`; `TextFinder<'n>` for repeated needles; `ClassIter<'a>` for tokens. `find_text_all` / `TextFinder::find_iter` return `memchr::memmem::FindIter`, so the public API exposes a third-party type (and its semver).

## Testing Strategy

- In-file unit tests: 30+ in `scan.rs` (including four parity tests vs scalar on a 13-case corpus), 19 in `text.rs` (incl. two parity tests), 22 in `whitespace.rs` (incl. parity over 12 attrs x 10 targets and a 1M-token linear-time test), 1 in `mod.rs`.
- Behavioral integration: `tests/acceptance_274.rs` class-token semantics through the public `Soup` API.
- Doc-tests compile only (see spec Open Questions).
- Gaps: randomized/property parity, `TextFinder` with empty needle, `find_close_tag` with trailing `<`, `simd_impl` content, tests for default-feature `has_class` parity.

## Performance

No claim of acceleration. `benches/simd.rs` compares `memchr` wrappers and scalar class loops with naive scalar baselines. Class matching is O(n) with no allocation. Any real vector speed-up comes from `memchr` internals on large buffers.

## Security

No `unsafe`, no allocation in class helpers, no cryptography. Inputs are untrusted-safe: all slice indexing is guarded.

## Constitution Compliance

| Rule | Status |
|------|--------|
| `unsafe_code = deny` | Compliant |
| No `unwrap`/`expect` | Compliant in module; tests use `assert_eq!` only |
| `missing_docs` | Public items documented; `TextFinder` methods lack `# Examples` |
| pedantic/nursery clippy | Enforced in CI |
| PQC | N/A |
| Doc-tests runnable | Violated: examples are never invoked |

## Risks

| Risk | Impact | Mitigation |
|------|--------|-----------|
| Stale "SIMD" claims in CLAUDE.md, CHANGELOG, rules | Misleading contributors | Update docs; record history only in CHANGELOG |
| Public `memchr` type in API | Semver coupling | Wrap or document |
| `simd_impl` label implies capability | User confusion | Rename or remove |
| Unused `memchr` dep without feature | Build cost | Make optional |

## Contracts

| Item | Preconditions | Postconditions | Undefined / unspecified |
|------|---------------|----------------|-------------------------|
| `find_tag_start`, `find_tag_end`, `find_attr_delimiter` | any slice | index of first matching byte or `None`; index `< len` | - |
| `scan_until_any(bytes, needles)` | any slices | first index where `bytes[i]` is in `needles`, `None` if `needles` is empty | Duplicate needles allowed |
| `find_close_tag`, `find_self_close` | any slice | index `i` with `bytes[i..i+2] == "</"` / `"/>"` and `i+1 < len` | - |
| `find_text(h, n)` | any slices | leftmost match index; `Some(0)` for empty `n` | - |
| `find_text_all`, `count_text` | any slices | non-overlapping matches ascending | Empty needle iteration semantics follow `memchr` (not tested) |
| `contains_text` | any slices | equals `find_text(..).is_some()` | - |
| `TextFinder::new(n)` | `n` outlives finder | precompiled finder | - |
| `contains_class(attr, t)` | valid `&str` | true iff exact ASCII-whitespace token; false if either empty | Not Unicode-whitespace aware by design |
| `split_classes(attr)` | valid `&str` | zero-alloc tokens, fused | - |
| `simd_impl()` | none | non-empty static label | Label does not guarantee vectorization |
