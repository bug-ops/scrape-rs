---
tags: [sdd, tasks, cli]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[../product/SRS]]"]
---

# CLI tasks (scrape-cli)

## Progress

Implemented and verified tasks are ticked; unticked boxes are gaps, discrepancies and recommended follow-ups found while reverse-engineering. Tasks T-CLI-001..T-CLI-012 describe existing behaviour; T-CLI-013..T-CLI-022 are gap tasks.

```mermaid
flowchart LR
    T1[T-CLI-001 args] --> T2[T-CLI-002 extraction]
    T2 --> T3[T-CLI-003 stdin/files]
    T3 --> T4[T-CLI-004 formats]
    T4 --> T5[T-CLI-005 exit codes]
    T4 --> T6[T-CLI-006 pipe]
    T1 --> T7[T-CLI-007 fetch]
    T7 --> T8[T-CLI-008 REPL]
    T2 --> T9[T-CLI-009 explain]
    T4 --> T13[T-CLI-013 text -0 named]
    T4 --> T14[T-CLI-014 empty/filename consistency]
    T1 --> T15[T-CLI-015 exit code 2 vs 4]
    T7 --> T17[T-CLI-017 timeout 0 / redirects]
```

### T-CLI-001: Argument parsing and validation
**Context**: clap derive surface with post-parse validation and exit code 4.
**Spec reference**: [[spec#FR-CLI-001]], [[spec#FR-CLI-002]], [[spec#FR-CLI-004]], [[spec#FR-CLI-005]], [[spec#FR-CLI-006]], [[spec#FR-CLI-009]]
**Acceptance criteria**:
- [x] Positional selector and files, stdin fallback (`test_basic_extraction`, `test_stdin_input`)
- [x] `--select` turns positionals into files (`test_select_reads_every_positional_as_a_file`)
- [x] Missing selector and CSV without `--select` exit 4 (`test_missing_selector`, `test_csv_requires_named_selectors`)
- [x] Filename display rule (`test_show_filename_*`)
- [x] Invalid `--select` value without `=` exit 4 is covered by a test
**Dependencies**: none
**Files**: `crates/scrape-cli/src/args.rs`
**Complexity**: low

### T-CLI-002: Extraction core
**Context**: compile selectors once, extract text/attribute, first-only, capture level.
**Spec reference**: [[spec#FR-CLI-011]], [[spec#FR-CLI-012]], [[spec#FR-CLI-013]], [[spec#FR-CLI-014]], [[spec#FR-CLI-015]], [[spec#FR-CLI-016]]
**Acceptance criteria**:
- [x] Invalid selector errors name the selector (and name) once (`test_invalid_selector_error_names_selector_and_cause`)
- [x] Attribute and first-only (`test_extract_attribute`, `test_extract_first_only`)
- [x] Markup capture for json/html on every path (`test_markup_output_named_selectors_includes_outer_html`)
- [x] Depth limit reported (`test_extract_reports_exceeded_depth`)
**Dependencies**: T-CLI-001
**Files**: `crates/scrape-cli/src/extract.rs`
**Complexity**: medium

### T-CLI-003: Stdin and parallel file input
**Context**: rayon batch with stable order, per-file isolation, `-q`.
**Spec reference**: [[spec#FR-CLI-017]], [[spec#FR-CLI-018]], [[spec#FR-CLI-019]], [[spec#FR-CLI-020]], [[spec#FR-CLI-021]]
**Acceptance criteria**:
- [x] Per-file failure keeps other output, exit 2 (`test_multi_file_errors_name_the_file_unless_quiet`)
- [x] `-j` pool (`accept_447_cli.rs`)
- [x] Results keep input order (confirmed by reading `par_iter().collect()`; no ordering test, see T-CLI-019)
**Dependencies**: T-CLI-002
**Files**: `crates/scrape-cli/src/batch.rs`, `crates/scrape-cli/src/main.rs`
**Complexity**: medium

### T-CLI-004: Output formatters
**Context**: text, JSON, HTML, CSV formatters.
**Spec reference**: [[spec#FR-CLI-022]], [[spec#FR-CLI-023]], [[spec#FR-CLI-025]], [[spec#FR-CLI-026]], [[spec#FR-CLI-027]], [[spec#FR-CLI-028]], [[spec#FR-CLI-030]]
**Acceptance criteria**:
- [x] Unit tests per formatter (`output/*.rs`)
- [x] JSON object vs string rule (`test_an_element_is_an_object_and_a_missing_value_is_null`)
- [x] HTML outer HTML (`test_html_output_stdin_prints_outer_html`)
- [x] CSV uneven columns (`test_format_named_pads_short_and_missing_cells`)
- [x] Colour output is tested (FR-CLI-024)
**Dependencies**: T-CLI-002
**Files**: `crates/scrape-cli/src/output/*.rs`
**Complexity**: medium

### T-CLI-005: Exit-code contract
**Context**: `Status` mapped to 0/1/2, validation 4.
**Spec reference**: [[spec#FR-CLI-032]], [[spec#FR-CLI-033]]
**Acceptance criteria**:
- [x] 0, 1, 2, 4 each reproduced by a test
- [x] `-q` suppresses messages not codes (`test_quiet_invalid_selector_with_files_exits_2`)
**Dependencies**: T-CLI-001, T-CLI-003
**Files**: `crates/scrape-cli/src/main.rs`
**Complexity**: low

### T-CLI-006: Closed-pipe tolerance
**Spec reference**: [[spec#FR-CLI-031]]
**Context**: `PipeWriter` and REPL broken-pipe handling.
**Acceptance criteria**:
- [x] Unit tests for the writer and an end-to-end test over six modes
**Dependencies**: T-CLI-004
**Files**: `crates/scrape-cli/src/output/pipe.rs`, `crates/scrape-cli/src/main.rs`
**Complexity**: low

### T-CLI-007: Bounded URL fetch
**Context**: `--url`, `--timeout`, size cap, https-only, URL-free messages.
**Spec reference**: [[spec#FR-CLI-007]], [[spec#FR-CLI-008]], [[spec#FR-CLI-036]], [[spec#FR-CLI-037]], [[spec#FR-CLI-038]], [[spec#FR-CLI-039]], [[spec#FR-CLI-040]], [[spec#FR-CLI-041]], [[spec#FR-CLI-042]], [[spec#FR-CLI-052]]
**Acceptance criteria**:
- [x] Fetch, 404, oversize, timeout against a local server (`acceptance_272.rs`)
- [x] No URL/Location leak (`test_url_malformed_redirect_does_not_leak_location_into_stderr`)
- [x] https to http hop refused (`test_https_fetch_refuses_a_plaintext_hop`)
- [x] `--timeout` range (`test_oversized_timeout_is_rejected`)
- [ ] End-to-end test of an https to http redirect through a real server (only the agent-level check is tested)
**Dependencies**: T-CLI-001
**Files**: `crates/scrape-cli/src/fetch.rs`, `crates/scrape-cli/Cargo.toml`
**Complexity**: high

### T-CLI-008: Interactive REPL
**Context**: `:load`, `:url`, `:explain`, `:count`, `:tree`, `:history`, `:help`, `:quit`, bare selectors.
**Spec reference**: [[spec#FR-CLI-043]] to [[spec#FR-CLI-051]]
**Acceptance criteria**:
- [x] Session loop, history, usage messages (`repl.rs` tests)
- [x] `:tree` pre-order and cap (`acceptance_272.rs`)
- [x] Failed load keeps previous document
- [x] `:url` honours `--timeout`
- [x] Banner lists every command (OQ-CLI-012) (resolved by #478: it points to `:help`)
**Dependencies**: T-CLI-007
**Files**: `crates/scrape-cli/src/repl.rs`
**Complexity**: medium

### T-CLI-009: Explain mode
**Spec reference**: [[spec#FR-CLI-034]]
**Context**: `--explain` prints core's explanation.
**Acceptance criteria**:
- [x] Eleven integration tests over selector kinds and errors
**Dependencies**: T-CLI-001
**Files**: `crates/scrape-cli/src/main.rs`
**Complexity**: low

### T-CLI-010: Diagnostics
**Spec reference**: [[spec#FR-CLI-035]]
**Context**: tracing to stderr, off by default, host-only fetch log.
**Acceptance criteria**:
- [x] `test_url_debug_log_names_host_but_not_path_or_query`
**Dependencies**: T-CLI-007
**Files**: `crates/scrape-cli/src/main.rs`, `crates/scrape-cli/src/fetch.rs`
**Complexity**: low

### T-CLI-011: Help and clap surface
**Spec reference**: [[spec#FR-CLI-010]]
**Context**: `--help`, `--version`, usage errors.
**Acceptance criteria**:
- [x] Usage error exit 2 observed (`test_oversized_timeout_is_rejected`)
- [ ] A test asserts `--help` exits 0 and shows the EXAMPLES block
**Dependencies**: T-CLI-001
**Files**: `crates/scrape-cli/src/args.rs`
**Complexity**: low

### T-CLI-012: Feature gating of `url`
**Spec reference**: [[spec#FR-CLI-052]]
**Context**: all `cfg(feature = "url")` sites compile both ways.
**Acceptance criteria**:
- [x] Default build covered by CI nextest
- [x] A CI job builds and tests with `--no-default-features` (the `not(url)` REPL test only runs then)
**Dependencies**: T-CLI-007
**Files**: `crates/scrape-cli/Cargo.toml`, `.github/workflows/ci.yml`
**Complexity**: low

### T-CLI-013: Gap: `-0` for named text output
**Context**: `TextOutput::format_named` uses `writeln!` and ignores the delimiter (OQ-CLI-001).
**Spec reference**: [[spec#FR-CLI-023]], [[spec#FR-CLI-025]]
**Acceptance criteria**:
- [x] Decide intended behaviour; apply `delimiter` in `format_named` or reject `-0` with `-s` (#380: applied)
- [x] Test with `-0 -s a=p` (`test_null_delimiter_ends_named_text_records`)
**Dependencies**: T-CLI-004
**Files**: `crates/scrape-cli/src/output/text.rs`
**Complexity**: low

### T-CLI-014: Gap: empty results and filename in JSON/CSV
**Context**: stdin prints `[]`, files print nothing for empty single results; JSON/CSV carry no filename (OQ-CLI-002, OQ-CLI-003).
**Spec reference**: [[spec#FR-CLI-021]], [[spec#FR-CLI-026]]
**Acceptance criteria**:
- [x] Specify one rule for empty single results in both paths (#403)
- [x] Decide how a JSON consumer correlates documents with files (for example a filename field or documented ordering) (#380: `file` field)
- [x] Tests for both (`accept_batch342_cli.rs`)
**Dependencies**: T-CLI-004
**Files**: `crates/scrape-cli/src/main.rs`, `crates/scrape-cli/src/output/json.rs`
**Complexity**: medium

### T-CLI-015: Gap: single exit code for `--url` conflicts
**Context**: clap conflict exits 2, manual conflict exits 4 (OQ-CLI-004).
**Spec reference**: [[spec#FR-CLI-007]]
**Acceptance criteria**:
- [x] One documented code for both paths
- [ ] `test_url_conflicts_with_files` asserts the code
**Dependencies**: T-CLI-001
**Files**: `crates/scrape-cli/src/args.rs`, `crates/scrape-cli/tests/acceptance_272.rs`
**Complexity**: low

### T-CLI-016: Gap: validation of `--select` and duplicates
**Context**: duplicate names collapse, empty names accepted, `-i`/`--explain` bypass the early shift quirk (OQ-CLI-007, OQ-CLI-011).
**Spec reference**: [[spec#FR-CLI-002]], [[spec#FR-CLI-003]]
**Acceptance criteria**:
- [x] Duplicate or empty names are rejected (exit 4) or documented (#379: duplicates rejected; empty names in OQ-CLI-007)
- [ ] `--explain` with `--select` behaves defined
**Dependencies**: T-CLI-001
**Files**: `crates/scrape-cli/src/args.rs`
**Complexity**: low

### T-CLI-017: Gap: fetch policy pinning
**Context**: `--timeout 0`, redirect limit and env proxy rely on `ureq` defaults (OQ-CLI-009, OQ-CLI-014).
**Spec reference**: [[spec#FR-CLI-039]], [[spec#FR-CLI-041]]
**Acceptance criteria**:
- [ ] `--timeout 0` rejected or tested
- [ ] Redirect limit set explicitly or documented
- [x] `cargo tree -i ring` and TLS provider PQC status recorded (project policy; [[spec#NFR-SEC-CLI-005]], #310)
**Dependencies**: T-CLI-007
**Files**: `crates/scrape-cli/src/fetch.rs`, `crates/scrape-cli/src/args.rs`
**Complexity**: medium

### T-CLI-018: Gap: non-UTF-8 file and stdin input
**Context**: strict UTF-8 for files/stdin, lossy for fetched bodies (OQ-CLI-008).
**Spec reference**: [[spec#FR-CLI-017]]
**Acceptance criteria**:
- [x] Policy decided and tested for both paths (UTF-8 unless `--encoding`; [[spec#FR-CLI-017]], [[spec#FR-CLI-055]])
**Dependencies**: T-CLI-003
**Files**: `crates/scrape-cli/src/main.rs`, `crates/scrape-cli/src/batch.rs`
**Complexity**: low

### T-CLI-019: Gap: missing tests
**Context**: behaviours read from code without tests.
**Spec reference**: [[spec#FR-CLI-003]], [[spec#FR-CLI-018]], [[spec#FR-CLI-021]], [[spec#FR-CLI-024]], [[spec#FR-CLI-028]]
**Acceptance criteria**:
- [x] `-s foo` exit 4
- [x] Batch order equals input order with `-j 4` over many files (`batch.rs` `test_results_are_emitted_in_the_order_of_the_files`, `output_hardening.rs`)
- [x] `-c always` prefix escape codes (`output_hardening.rs`)
- [x] HTML `--` comment rewrite for a filename (`output/html.rs` `test_format_single_with_filename`)
- [ ] `-o json` and `-o csv` on stdin with no match
- [x] Missing attribute with `-a` yields no value (#407)
**Dependencies**: T-CLI-004
**Files**: `crates/scrape-cli/tests/cli_test.rs`
**Complexity**: low

### T-CLI-020: Gap: documentation drift
**Context**: README CSV quoting example, performance claims, project rules mentioning `--streaming`/`--batch`, stale REPL banner (OQ-CLI-005, 006, 012, 013).
**Spec reference**: [[spec#OQ-CLI-005]]
**Acceptance criteria**:
- [ ] tech-writer corrects README and rules file; REPL banner updated by a developer
**Dependencies**: none
**Files**: `crates/scrape-cli/README.md`, `.claude/rules/continuous-improvement.md`, `crates/scrape-cli/src/repl.rs`
**Complexity**: low

### T-CLI-021: Gap: CLI benchmark
**Context**: README performance claims have no benchmark in this crate.
**Spec reference**: [[spec#NFR-PERF-CLI-001]]
**Acceptance criteria**:
- [x] Reproducible benchmark of batch mode or claims removed
**Dependencies**: none
**Files**: `crates/scrape-cli/`
**Complexity**: medium

### T-CLI-022: Gap: stdin from a terminal
**Context**: tool blocks silently when stdin is a TTY and no input is given (OQ-CLI-010).
**Spec reference**: [[spec#FR-CLI-017]]
**Acceptance criteria**:
- [ ] Decide whether to hint or error on a TTY stdin; test with a pty or document
**Dependencies**: T-CLI-003
**Files**: `crates/scrape-cli/src/main.rs`
**Complexity**: low

## Change url-encoding-streaming-handlers (2026-12-29)

### T-CLI-023: Fetch raw bytes and decode by the page's encoding (#461-#464)
**Spec reference**: [[spec#FR-CLI-040]], [[spec#FR-CLI-047]], [[spec#FR-CLI-055]]
**Acceptance criteria**:
- [x] An unsupported header charset exits 2
- [x] `meta`, BOM, `--encoding` and header charset decide in the order of FR-CLI-040 for any content type
- [x] A transcoded body keeps its last character
**Files**: `fetch.rs`, `input.rs`, `repl.rs`, `Cargo.toml`

### T-CLI-024: Exit 2 for every option conflict (#453)
**Spec reference**: [[spec#FR-CLI-032]]
**Acceptance criteria**:
- [x] `--url` with files, `--strip`/`--separator` with `-o html` and `--stream` with another `-o` exit 2
**Files**: `args.rs`

## Changes resolve-docs-charset-backlog and resource-bounds (2026-12-29)

### T-CLI-025: Read the charset from a non-ASCII `Content-Type` header (#466)
**Spec reference**: [[spec#FR-CLI-040]]
**Acceptance criteria**:
- [x] The charset is read and a non-ASCII charset is not echoed to a terminal (`url_charset_cli.rs`)
**Files**: `fetch.rs`

### T-CLI-026: No URL in `--interactive` help without the `url` feature
**Spec reference**: [[spec#FR-CLI-010]]
**Acceptance criteria**:
- [x] Help follows the feature (`args.rs` `test_interactive_help_mentions_a_url_only_with_the_url_feature`)
**Files**: `args.rs`

### T-CLI-027: Escape control characters on a terminal (#474)
**Spec reference**: [[spec#FR-CLI-060]], [[spec#FR-CLI-010]]
**Acceptance criteria**:
- [x] All four formats, the REPL and usage errors show controls as text on a terminal
- [x] Pipes and files get the bytes unchanged
**Files**: `terminal.rs`, `output/`, `repl.rs`, `args.rs`, `main.rs`

### T-CLI-028: Bound output memory (#474)
**Spec reference**: [[spec#FR-CLI-061]]
**Acceptance criteria**:
- [x] Matches are rendered one at a time
- [x] A worker holds at most 4 MiB per file and larger output keeps order and bytes
**Files**: `extract.rs`, `output/bounded.rs`, `main.rs`

## Change gated-release-cli-records (2026-12-30)

### T-CLI-029: Per-record extraction with `--each` (#481)
**Spec reference**: [[spec#FR-CLI-062]], [[spec#FR-CLI-063]], [[spec#FR-CLI-064]]
**Acceptance criteria**:
- [x] Three products with one missing price give three records with one null
- [x] Table rows with a missing cell stay aligned
- [x] One field takes text and another an attribute
- [x] Existing output without `--each` is unchanged
**Files**: `records.rs`, `args.rs`, `output/`

### T-CLI-030: Output size controls (#482, #485)
**Spec reference**: [[spec#FR-CLI-065]], [[spec#FR-CLI-066]], [[spec#FR-CLI-067]]
**Acceptance criteria**:
- [x] `--limit`, `--json-keys` and `--exclude` behave and conflict as specified
**Files**: `args.rs`, `document.rs`, `output/`

### T-CLI-031: Typed errors and hints (#483)
**Spec reference**: [[spec#FR-CLI-069]], [[spec#FR-CLI-070]]
**Acceptance criteria**:
- [x] Every kind is reported as one JSON line
- [x] Hints appear in text and JSON errors
**Files**: `failure.rs`, `main.rs`

### T-CLI-032: Absolute URLs (#484)
**Spec reference**: [[spec#FR-CLI-068]]
**Acceptance criteria**:
- [x] Relative values resolve against the base
- [x] User info of the base is not printed
- [x] A base over 8 KiB is not used
**Files**: `urls.rs`, `Cargo.toml`

### T-CLI-033: Safe text and CSV output
**Spec reference**: [[spec#FR-CLI-060]], [[spec#FR-CLI-071]], [[spec#FR-CLI-072]]
**Acceptance criteria**:
- [x] Labelled lines escape line breaks
- [x] Bidirectional controls are escaped on a terminal
- [x] `--escape-formulas` covers the cases of FR-CLI-071 in writer tests
**Files**: `output/`, `terminal.rs`

### T-CLI-034: REPL texts and charset parameters (#478, #472, #471)
**Spec reference**: [[spec#FR-CLI-043]], [[spec#FR-CLI-048]], [[spec#FR-CLI-040]]
**Acceptance criteria**:
- [x] The banner points to `:help`
- [x] No `:url` in texts without the feature
- [x] A quoted `;` does not split the `Content-Type` header
**Files**: `repl.rs`, `fetch.rs`
