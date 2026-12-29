---
tags: [sdd, findings]
created: 2026-12-20
status: reverse-engineered
related: ["[[BRD]]", "[[SRS]]", "[[traceability]]"]
---

# Findings Register: Discrepancies and Defects

Collected while reverse-engineering the specifications. Each entry also appears as an open question in the owning capability spec. Source code was not modified and no GitHub issues were filed; entries are candidates for triage (priority labels P0-P4 to be assigned by the maintainer).

Severity is the analyst estimate recorded in each digest.

This register is a snapshot of 2026-12-20. The entries about `simd`, `memchr`, parse error spans, `EncodingError`, `as_element_name`, unused optimization hints and `SoupConfigBuilder` are resolved by the `p1-p3-backlog` change.

Status checked at 0.4.0 (2026-12-29). Resolved since the earlier note:

- Book findings (`docs/src` is now `book/src`, #343): missing CLI, streaming, parallel and `CompiledSelector` chapters; "Identical API" and "Stable" claims; unverifiable book performance figures; Node 20 claim; wrong WASM import path; missing strict-mode doctype documentation.
- OQ-CLI-004, OQ-CLI-008 and OQ-CLI-015; the README `SoupOptions` import; `fuzz/` not wired to CI; the `ring` lock entry (inactive, `cargo tree -i ring` is empty); TLS PQC status of the CLI (recorded in NFR-SEC-CLI-005, open risk #310).

Unsubstantiated performance figures remain in the root and crate READMEs.

## dom, parser

1. parser/sink.rs:296-304 | low-medium | ParseError spans never populated (always None); line()/column()/span_context() unreachable from real parses (task T-PARSE-022).
2. parser/error.rs EncodingError | low | variant never constructed outside tests (T-PARSE-023).
3. parser/sink.rs:513 | low | TreeSink::get_template_contents panic! on non-template handle, against no-panic rule (T-PARSE-025).
4. docs/parsing.md + CHANGELOG | low | strict-mode rejection of document without DOCTYPE has no test (T-PARSE-021).
5. parser/fragment.rs test_parse_fragment_multiple_roots | low | stale comment ("body is container") and vacuous assertion; container identity for multi-root fragments unpinned (T-PARSE-026).
6. soup.rs:172-174, 279-282 | medium (UX) | Soup::parse/parse_fragment* swallow ParseError (incl. MaxDepthExceeded) and return an empty document; documented but a footgun.
7. parser/tests.rs | low | test_parse_malformed_html_no_panic always-true assertion; test_parse_unicode_content has no Unicode; default-config test omits strict_mode.
8. dom/document.rs append_child (~l.125) | low | validity checked only by debug_assert!; release leaves dangling parent link. No double-attach/cycle protection; Building mutators still pub despite CHANGELOG #321 note.
9. dom/node.rs as_element_name | low | deprecated since 0.2.0 retained (pre-1.0 policy says remove); "backward compatibility" alias comment on Document.
10. dom/document.rs nodes()/len() | low | expose synthetic detached `template-contents` elements (parser/sink.rs make_element).
11. dom/tag_id.rs | info | TagId covers 112 tags; svg/math/font/center etc. are Unknown; is_tag(Unknown) true for any custom tag; undocumented.
12. dom tests | low | no direct tests for insert_before, remove_from_parent, reparent_children, seal(), is_tag, exhaustive TagId roundtrip.
13. lib.rs crate docs | info | still list "SIMD acceleration" feature while CHANGELOG #333 removed SIMD claims elsewhere.
14. parser/mod.rs docs | info | module/trait examples are rust,ignore (not compiled).

## query, soup-api

1. soup-api | serialize.rs serialize_node / utils.rs escape_text | text inside script/style is HTML-escaped, corrupting scripts on round trip | medium
2. soup-api | dom/node.rs:39, serialize.rs | attributes in HashMap, so outer_html/to_html attribute order is non-deterministic | medium
3. query | query/explain.rs calculate_specificity | structural pseudo-classes (:first-child, :nth-child, :empty, :root) not counted; :not counted as flat +1; Is/Where/Has arms unreachable | low
4. query | query/selector.rs:184-194 + error.rs | message duplicated ("invalid selector: invalid selector at line..") and span always None so line()/column() None for parser errors | low
5. query | query/explain.rs | OptimizationHint::UseIdSelector and PreferChildCombinator never emitted | low
6. query | selector.rs | :link, :any-link, :root, :is/:where/:has rejection, type/attr-name case folding, `i` flag untested | low (test gap)
7. query | docs/src, query/mod.rs | pseudo-class docs incomplete; lib.rs claims "full CSS selector support" and "SIMD acceleration" (changelog says SIMD claims removed) | low
8. soup-api | soup.rs Soup::parse / from_file | depth overflow silently yields empty Soup; from_file has no config/error visibility | low-medium
9. soup-api | tag.rs closest | excludes self (differs from DOM Element.closest); rustdoc silent | low
10. soup-api | lib.rs / soup.rs | SoupConfigBuilder not re-exported at crate root | low
11. soup-api | soup.rs from_file, parse_fragment_with_config(blank), Tag cross-document eq, HtmlSerializer defaults | no direct tests | low
12. query | explain.rs / phase19_edge_cases.rs | wall-clock timing tests may flake | low
13. query | find.rs scoped search | combinators evaluated against whole tree (ancestors outside scope participate); undocumented and untested | low

## streaming, simd, parallel

1. medium: parse_batch/parse_batch_owned silently turn parse failures into empty Soup (parallel/batch.rs:parse_batch, soup.rs:173) while parse_batch_with_config returns results.
2. low-med: simd doc examples never execute (`fn example()` never called) in scan.rs, text.rs, whitespace.rs, mod.rs.
3. low-med: CLAUDE.md, .claude/rules/continuous-improvement.md and old CHANGELOG entries (CHANGELOG.md:305,361,438) still describe hardware SIMD dispatch; code is memchr + scalar.
4. low: simd/mod.rs:5-6 says parser/selector do not call helpers, but tag.rs:191,794 and query/filter.rs:195 call contains_class.
5. low: simd_impl() label misleading (aarch64 always "NEON"); test only asserts non-empty.
6. low: memchr is a non-optional dependency (Cargo.toml:26) used only under src/simd.
7. low: stale O(1)-memory claims (CHANGELOG.md:259, CLAUDE.md, continuous-improvement.md) vs streaming/mod.rs docs; CLI `--streaming` referenced in rules does not exist.
8. low: streaming strict_mode, remove/remove_and_keep_content, attributes(), meta charset untested; elements_count counts handler invocations (double count with two handlers); bytes_processed incremented before a failing write.
9. low: StreamingConfig/StreamingElement doc examples are `ignore`.
10. low: parallel/mod.rs doc says version "0.1"; speedup claims unverified; test_parse_batch_with_config_max_depth asserts length only.
11. low: binding parity (Python n_threads, Node none, WASM sequential and config-less).
12. low: public API leaks memchr::memmem::FindIter.

## cli

- OQ-CLI-001 | crates/scrape-cli/src/output/text.rs format_named | -0 ignored for named text output | low-medium
- OQ-CLI-002 | crates/scrape-cli/src/main.rs run_single vs run_files | empty single results printed on stdin path ([] / header) but skipped for files | medium
- OQ-CLI-003 | output/json.rs, output/csv.rs | filename ignored in JSON and named CSV; no way to correlate multi-file JSON documents | medium
- OQ-CLI-004 | args.rs parse_and_validate vs clap conflicts_with | --url + files exits 2 (clap) or 4 (manual); test asserts only failure | low
- OQ-CLI-005 | crates/scrape-cli/README.md Output formats | CSV example shows quoted values; csv crate does not quote | low
- OQ-CLI-006 | .claude/rules/continuous-improvement.md | references nonexistent --streaming/--batch | low
- OQ-CLI-007 | args.rs parse_selects / extract.rs Matches::Named | duplicate --select names collapse; empty name accepted | low
- OQ-CLI-008 | main.rs read_input, batch.rs | strict UTF-8 for files/stdin vs lossy fetch | low-medium
- OQ-CLI-009 | args.rs timeout | --timeout 0 allowed, behaviour untested | low
- OQ-CLI-010 | main.rs read_input | blocks on TTY stdin | low
- OQ-CLI-011 | args.rs parse_and_validate | selector shift occurs before -i/--explain early return | low
- OQ-CLI-012 | repl.rs:72-75 | banner omits :count and :tree | low
- OQ-CLI-013 | README Performance | unsubstantiated 10-50x / 50-70% claims | low
- OQ-CLI-014 | fetch.rs | redirect limit, proxy env and TLS PQC provider rely on ureq/rustls defaults | low-medium (PQC policy)
- OQ-CLI-015 | batch.rs | -j 0 unvalidated | low

## bindings

1. MEDIUM crates/scrape-wasm/src/soup.rs:42,214 - `Option<SoupConfig>` taken by value: wasm-bindgen moves the JS config handle, so reusing one config for several `new Soup(...)` fails (untested; needs confirmation).
2. MEDIUM crates/scrape-py/src/lib.rs:36-68 and crates/scrape-wasm/src/lib.rs:56 - `parse_batch`/`parseBatch` lack a `config` argument (Node has it, crates/scrape-node/src/batch.rs:35); batches cannot use strict mode or custom max_depth in Python/WASM.
3. MEDIUM crates/scrape-wasm/Cargo.toml (wasm-opt flags) vs crates/scrape-wasm/README.md browser table and docs/src/getting-started/installation.md:123 - `--enable-bulk-memory`/`--enable-nontrapping-float-to-int` contradict advertised Firefox 75 / Safari 13 / Chrome 57 minimums; two docs disagree with each other.
4. LOW crates/scrape-py/src/tag.rs:309 - `__len__` without `__bool__`: leaf Tag (and empty Soup, soup.rs:226) is falsy.
5. LOW crates/scrape-py/src/soup.rs:51 - `from_file(path: &str)` rejects pathlib.Path; I/O errors are ValueError not OSError.
6. LOW crates/scrape-node/README.md:125 - imports non-existent `SoupOptions` type (declared type is `SoupConfig`).
7. LOW docs/src/getting-started/installation.md:197 - WASM import path `node_modules/@fast-scrape/wasm/scrape_wasm.js` does not exist (package exposes ./pkg/scrape_wasm.js).
8. LOW crates/scrape-wasm/README.md vs installation.md - bundle size claims (285 KB gzip vs ~400 KB / ~120 KB gzip) inconsistent; analyze-size.sh limit 500 KB not run in CI.
9. LOW crates/scrape-wasm/js/index.d.ts - hand-written, unpublished, checked by name only (scripts/check-dts.mjs); types can diverge from generated pkg/scrape_wasm.d.ts.
10. LOW crates/scrape-wasm/src/tag.rs:83 - `let _ = Reflect::set(...)` silently swallows errors in `attrs`.
11. LOW cross-binding error text: WASM selector errors lack "Invalid CSS selector:" prefix used by Py/Node (src/error.rs in py/node vs wasm soup.rs); Py/Node drop the source span.
12. LOW tests: preserve_whitespace/include_comments only round-trip-tested in all three bindings (no output assertions); misnamed tests: crates/scrape-py/tests/test_fragment_and_extraction.py:368, crates/scrape-node/tests/fragment_and_extraction.test.js:386 and :243, crates/scrape-wasm/tests/web.rs:944.
13. LOW crates/scrape-py/python/scrape_rs/__init__.pyi - lacks Soup/Tag `__str__`; test_stub_parity.py ignores dunders and signatures; PyTagIterator unstubbed.
14. LOW crates/scrape-node/package.json engines node>=20 but CI matrix is 22/24/25 (.github/workflows/ci.yml:315-319).
15. LOW crates/scrape-wasm: no test for parseBatch error index, fragment max_depth error, attrs content, error message text; package is ESM-only (exports has only `import`).
16. LOW docs/src/README.md:12 "Identical API" and "Stable" status (lines 100-103) vs pyproject Alpha classifier, v0.3.0 and the divergences in specs/bindings-python/parity-matrix.md section 8.
17. INFO Python Tag.attrs / Node attrs / WASM attrs order follows a HashMap (unspecified).

No new GitHub issues filed (read-only task); candidates: findings 1-3 (P2), 4-7 (P3).

## build-ci, release

1. CONTRIBUTING.md Releasing: tokens CARGO_REGISTRY_TOKEN/NPM_TOKEN documented, workflow uses OIDC (medium, doc)
2. CONTRIBUTING.md: `gh workflow run release.yml -f dry_run=true` but release.yml has no workflow_dispatch (medium)
3. CONTRIBUTING.md/release.yml: git-cliff used, no cliff.toml; `git cliff >> CHANGELOG.md` incompatible with hand-written changelog (medium)
4. release.yml publish-crates needs only validate: crates.io irreversible publish before builds finish (medium/high)
5. release.yml github-release files: sdist and .node not attached (low)
6. release.yml: no smoke test of wheels/CLI binaries (medium)
7. release.yml publish-wasm: size >512000 only warns; docs say ~400KB (low)
8. release.yml: prerelease detection via contains(ref,'rc'); npm publish no --tag (low)
9. scripts/bump-version.sh update_lockfiles: `cargo update` updates all deps; uv/pnpm failures swallowed (medium)
10. bump script doesn't update SECURITY.md, docs install snippets; no WASM pkg version assert (low)
11. docs/src + crates/scrape-node/package.json claim Node >=20; CI tests 22/24/25 (medium)
12. docs/src README/migration perf claims (10-50x, 40,000x) unverifiable, inconsistent with root README (8x BS4, 2x Cheerio) (low/medium)
13. CLAUDE.md stale: Python 3.10-3.14, mmap feature, `url` feature non-default (low)
14. .github/codecov.yml flags python/node/wasm never uploaded; rust flag path core only vs workspace coverage (low)
15. fuzz/ not wired to CI, mise, Dependabot; edition 2021, outside workspace (medium)
16. Cargo.lock lists ring 0.17.14 via rustls-webpki while deny.toml bans ring; verify inactive (PQC policy) (medium, verify)
17. SECURITY.md: says forbid(unsafe_code), workspace uses deny; no private contact address (low)
18. docs.yml: no path filter, shared `pages` concurrency queues PR runs (low)
19. ISSUE_TEMPLATE/config.yml links to wiki; docs are on Pages (low)
20. Branch naming differs: CONTRIBUTING vs .claude/rules/branching.md (low)
21. MSRV raised 1.88->1.100 with no written policy (low)
22. release.yml validate/checkouts lack persist-credentials:false; inline ${{ github.ref_name }} in shell (low)
23. mdBook covers 7 pages only: no CLI, streaming, parallel, CompiledSelector, error reference (low, doc gap)
