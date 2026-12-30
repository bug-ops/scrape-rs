---
tags: [sdd, spec, cli]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[../product/SRS]]", "[[../soup-api/spec]]", "[[../query/spec]]"]
---

# CLI specification (scrape-cli)

Reverse-engineered from `crates/scrape-cli` at workspace version 0.3.0 (CHANGELOG `[0.3.0]`, PRs #321, #333, #336). Binary name: `scrape`.

## 1 Overview

### Problem

Shell users and pipelines need to pull text, attributes, or markup out of HTML with CSS selectors without writing a program in Rust, Python or Node.js. The tool must be scriptable: stable exit codes, machine-readable output, safe behaviour in pipes, and bounded network fetching.

### Goal

A single binary `scrape` that wraps `scrape-core` (`Soup`, `CompiledSelector`, `explain`) and provides:

- extraction from stdin, one or many files (parallel), or one URL (`--url`, feature `url`, default on);
- single-selector and named-selector (`--select NAME=SEL`) queries;
- output as text, JSON, HTML fragments, or CSV;
- an interactive REPL (`-i`) and selector explanation (`--explain`);
- documented exit codes 0/1/2/4.

### Out of Scope

- A `--batch` flag (multiple files are processed as a batch already); streaming is `--stream` (FR-CLI-056).
- Memory-mapped input (feature `mmap` was removed from core, #321).
- Writing or mutating HTML, XPath, configuration files, shell completions, authentication or custom headers for `--url`, POST requests, cookies.
- Parser and selector semantics: see [[../soup-api/spec]] and [[../query/spec]].

## 2 User Stories

### US-CLI-001: Extract text from a file or stdin
AS A shell user I WANT to run `scrape 'h1' page.html` or `curl ... | scrape 'h1'` SO THAT I get the text of every match.
- GIVEN an HTML document with one `h1` WHEN I run `scrape h1` on it THEN stdout is the text plus newline and exit code is 0.
- GIVEN no match WHEN I run it THEN stdout is empty and exit code is 1.

### US-CLI-002: Extract attributes and first match
AS A scripter I WANT `-a ATTR` and `-1` SO THAT I get link targets or a single value.
- GIVEN `<a href="/p">` WHEN `scrape -a href a` THEN stdout is `/p`.
- GIVEN three `p` WHEN `scrape -1 p` THEN only the first is printed.

### US-CLI-003: Several named fields at once
AS A data engineer I WANT `-s name=selector` repeated SO THAT one pass yields a record of fields (JSON object, CSV columns).
- GIVEN `-s title=h1 -s link=a` WHEN output is JSON THEN the result is an object with keys `title` and `link`, each an array.

### US-CLI-004: Batch files in parallel
AS A user with many files I WANT `scrape SELECTOR a.html b.html ...` SO THAT results arrive in input order with filename prefixes and a failing file does not hide the others.
- GIVEN one readable and one missing file WHEN I run it THEN the good file's matches are printed, the failure is named on stderr, and the exit code is 2.

### US-CLI-005: Fetch a URL safely
AS A user I WANT `-u URL [--timeout N]` SO THAT I extract from a remote page with bounded time and size, and no secrets leaking into logs.
- GIVEN an HTTP 404 WHEN I fetch THEN exit code is 2 and stderr names the status but not the URL.

### US-CLI-006: Machine-readable output
AS A pipeline author I WANT JSON/CSV/HTML/NUL-delimited output SO THAT downstream tools parse it reliably.
- GIVEN `-0 -a href a` WHEN piped to `xargs -0` THEN each value is terminated by NUL.

### US-CLI-007: Quiet pipelines
AS A user piping to `head` I WANT a closed stdout to be a normal end SO THAT no error text appears and the exit status reflects the extraction.
- GIVEN stdout closed WHEN extraction runs THEN stderr is empty and exit code is 0.

### US-CLI-008: Explore a document interactively
AS A user I WANT `scrape -i` with `:load`, `:url`, `:tree`, `:count`, `:explain` and bare selectors SO THAT I can experiment before scripting.
- GIVEN a loaded document WHEN I type a selector THEN up to ten matches are listed as `[n] <tag> text`.

### US-CLI-009: Understand a selector
AS A user I WANT `--explain SELECTOR` SO THAT I see specificity and optimization hints without a document.
- GIVEN `div.container` WHEN `scrape --explain div.container` THEN stdout starts with `Selector: div.container` and includes `Specificity:`.

## 3 Functional Requirements

### Argument parsing and validation

### FR-CLI-001: Positional selector and files
WHEN the user passes positional arguments THE SYSTEM SHALL treat the first as the CSS selector and the rest as input file paths; with no files it reads stdin.
**Priority**: must
**Source**: `crates/scrape-cli/src/args.rs` (`Args::selector`, `Args::files`)
**Verified by**: `crates/scrape-cli/tests/cli_test.rs` `test_basic_extraction`, `test_stdin_input`, `test_multiple_files`

### FR-CLI-002: Named selectors shift positionals into files
WHEN `--select NAME=SELECTOR` (`-s`, repeatable) or `-i` is given THE SYSTEM SHALL treat every positional argument, including the first, as an input file and SHALL ignore any positional selector role.
**Priority**: must
**Source**: `args.rs` `Args::parse_and_validate` (`args.selector.take()` then `files.insert(0, ..)`)
**Verified by**: `cli_test.rs` `test_select_reads_every_positional_as_a_file`, `test_multi_file_errors_name_the_file_unless_quiet`

### FR-CLI-003: Named selector syntax
WHEN a `--select` value contains no `=` THE SYSTEM SHALL print `Error: Invalid --select format: <value>. Use NAME=SELECTOR` and exit with code 4. The value is split at the first `=` so selectors may contain `=` (for example `a[href="x"]`). WHEN two values have the same name THE SYSTEM SHALL print `Error: Duplicate --select name: <name>` and exit with code 4. The values are parsed once, and the order of the command line is the order of the results (#379).
**Priority**: must
**Source**: `args.rs` `parse_and_validate`, `parse_named`, `NamedSelector`
**Verified by**: `args.rs` `test_parse_named_*`; `accept_batch342_cli.rs` `test_select_without_equals_exits_4`, `test_select_duplicate_name_exits_4`, `test_select_keeps_the_requested_order_in_every_format`

### FR-CLI-004: Selector required
WHEN neither a positional selector nor `--select` is given (and neither `-i` nor `--explain` is set) THE SYSTEM SHALL print `Error: Either <SELECTOR> or --select must be provided` and exit with code 4.
**Priority**: must
**Source**: `args.rs` `parse_and_validate`; `main.rs` `main`
**Verified by**: `cli_test.rs` `test_missing_selector`

### FR-CLI-005: CSV requires named selectors
WHEN `-o csv` is used without `--select` THE SYSTEM SHALL print `Error: CSV output requires --select for column names` and exit with code 4.
**Priority**: must
**Source**: `args.rs` `parse_and_validate`
**Verified by**: `cli_test.rs` `test_csv_requires_named_selectors`

### FR-CLI-006: Interactive and explain modes skip selector validation
WHEN `-i` or `--explain` is set THE SYSTEM SHALL return from validation before the "selector required", CSV and `--select` format checks. WHEN `-i` comes with more than one input file THE SYSTEM SHALL exit with code 4, and WHEN it comes with `-s`, `-o`, `-a`, `-1`, `-p`, `-0`, `-j`, `-H`, `--no-filename` or `--explain` clap SHALL reject it with code 2 (#408).
**Priority**: must
**Source**: `args.rs` `parse_and_validate`
**Verified by**: `cli_test.rs` `test_explain_simple_selector`, `test_repl_tree_prints_indented_preorder` (indirect)

### FR-CLI-007: `--url` excludes files
WHEN `--url` is combined with input files THE SYSTEM SHALL reject the invocation with exit code 2, a message containing "cannot be used with" and no stdout, whether clap parsed the input as FILES or as the selector (`ArgsError::Conflict`).
**Priority**: must
**Source**: `args.rs` (`url` `conflicts_with = "files"`; `parse_and_validate`)
**Verified by**: `crates/scrape-cli/tests/acceptance_272.rs` `test_url_conflicts_with_files`, `crates/scrape-cli/tests/accept_447_cli.rs`

### FR-CLI-008: Timeout bounds
WHEN `--timeout SECONDS` is given THE SYSTEM SHALL accept `u64` values from 0 to 86400 (default 30) and SHALL reject larger or non-numeric values through clap (exit code 2, message mentions `--timeout`).
**Priority**: must
**Source**: `args.rs` `MAX_TIMEOUT_SECS`, `Args::timeout`
**Verified by**: `cli_test.rs` `test_oversized_timeout_is_rejected`

### FR-CLI-009: Filename prefix rule
WHEN `--with-filename` is set THE SYSTEM SHALL show filenames; ELSE WHEN `--no-filename` is set it SHALL hide them; ELSE it SHALL show them only when more than one file is given. `--with-filename` with `--no-filename` is a usage error (exit 2). WHEN CSV output shows file names and a selector is named `file` THE SYSTEM SHALL exit with code 4 (#380).
**Priority**: must
**Source**: `args.rs` `Args::show_filename`
**Verified by**: `args.rs` `test_show_filename_explicit`, `test_show_filename_auto`; `cli_test.rs` `test_no_filename_flag`, `test_with_filename_flag`

### FR-CLI-010: Clap-generated surface
WHEN `--help` or `--version` is requested THE SYSTEM SHALL rely on clap output and exit with 0; in a build without the `url` feature the help of `--interactive` SHALL NOT mention a URL. WHEN clap detects a usage error THE SYSTEM SHALL print its message to stderr without colour, control characters as FR-CLI-060 says, and exit with clap's code 2. `--help` ends with an EXAMPLES block.
**Priority**: should
**Source**: `args.rs` (`#[command(after_help = ...)]`), `Args::parse_and_validate` (`Self::try_parse()`)
**Verified by**: `cli_test.rs` `test_oversized_timeout_is_rejected` (usage error exit 2); `args.rs` `test_interactive_help_mentions_a_url_only_with_the_url_feature`

### Extraction

### FR-CLI-011: Selector compiled once before any input
WHEN a run starts THE SYSTEM SHALL compile the positional selector (or each named selector) once, before reading any input, and SHALL fail with `Invalid CSS selector '<sel>': <cause>` (named: `... for '<name>': <cause>`), exit code 2, reporting the error exactly once even with many files.
**Priority**: must
**Source**: `extract.rs` `Query::single`, `Query::named`; `main.rs` `run`
**Verified by**: `cli_test.rs` `test_invalid_selector`, `test_invalid_selector_with_files_exits_2_and_is_reported_once`, `test_invalid_selector_error_names_selector_and_cause`, `test_invalid_named_selector_error_names_selector_and_cause`; `extract.rs` `test_extract_invalid_selector`

### FR-CLI-012: Text or attribute value
WHEN `-a ATTR` is not set THE SYSTEM SHALL use `Tag::text()` of each match; WHEN set it SHALL use the attribute value; an element that lacks it has no value: text and HTML output skip it, JSON writes `null`, CSV leaves the cell empty (#407). `-1` still selects the first matching element.
**Priority**: must
**Source**: `extract.rs` `to_extraction`
**Verified by**: `extract.rs` `test_extract_text`, `test_extract_attribute`, `test_extract_missing_attribute_has_no_value`; `cli_test.rs` `test_attribute_extraction`; `accept_batch342_cli.rs` `test_attribute_*`

### FR-CLI-013: First match only
WHEN `-1` is set THE SYSTEM SHALL return at most one match per selector for named selectors one per name, and with `--each` at most one record (the same limit as `--limit 1`).
**Priority**: must
**Source**: `extract.rs` `Extractor::select`
**Verified by**: `extract.rs` `test_extract_first_only`; `cli_test.rs` `test_first_only`

### FR-CLI-014: Capture level follows the output format
WHEN the output format is JSON or HTML THE SYSTEM SHALL capture attributes and outer HTML for each match; for text and CSV it SHALL capture text only. This holds for stdin, files, URL, single and named queries.
**Priority**: must
**Source**: `extract.rs` `Capture`, `From<OutputFormat> for Capture`; `main.rs` `run`
**Verified by**: `extract.rs` `test_extract_with_html`; `acceptance_272.rs` `test_markup_output_named_selectors_includes_outer_html`, `test_html_output_stdin_prints_outer_html`

### FR-CLI-015: Parser limits surface as run errors
WHEN a document exceeds a default parser limit (nesting depth 512, 1024 attributes on a tag, 100000 extra nodes) THE SYSTEM SHALL report that error, such as `maximum nesting depth of 512 exceeded`, for that input and exit with code 2 (stdin), or name the file on stderr and continue with other files.
**Priority**: must
**Source**: `extract.rs` `Extractor::extract` (`Soup::parse_with_config(.., SoupConfig::default())`); `main.rs` `run_single`, `run_files`
**Verified by**: `extract.rs` `test_extract_reports_exceeded_depth`; `cli_test.rs` `test_exceeding_max_depth_is_reported_for_stdin`, `test_exceeding_max_depth_is_reported_per_file`

### FR-CLI-016: Emptiness of results
WHEN no selector of a query matches an element that yields a value THE SYSTEM SHALL count the input as not matched (`Extractor::has_value`).
**Priority**: must
**Source**: `extract.rs` `Extractor::has_value`
**Verified by**: `extract.rs` `test_matches_have_a_value_only_with_one`

### Input handling

### FR-CLI-017: Stdin input
WHEN no files and no `--url` are given THE SYSTEM SHALL read all of stdin and process it as one document: as UTF-8, where non-UTF-8 input is an error (exit 2), or decoded as FR-CLI-055 says when `--encoding` is given.
**Priority**: must
**Source**: `input.rs` `Decoding::extract_reader`; `main.rs` `run_single`
**Verified by**: `cli_test.rs` `test_stdin_input`, `test_selector_with_unicode_content`; non-UTF-8 extraction input: none found (REPL variant covered by `test_repl_input_that_is_not_utf8_exits_2`)

### FR-CLI-018: Parallel file processing with stable order
WHEN files are given THE SYSTEM SHALL read and extract them on a rayon pool, keeping at most twice the thread count in work or waiting, and SHALL write and flush each result in input order as soon as it is ready; an output error stops further jobs. Output bytes, stderr order and exit codes do not depend on the thread count.
**Priority**: must
**Source**: `crates/scrape-cli/src/batch.rs`
**Verified by**: `crates/scrape-cli/tests/accept_427_cli.rs`

### FR-CLI-019: Thread count
WHEN `-j N` is set THE SYSTEM SHALL accept 0 to 1024 (0 means one thread per core) and reject other values as a usage error naming `--parallel` (exit 2); the batch runs on a rayon pool of N threads scoped to the call, otherwise on the global pool. A pool that cannot be built is a run error whose message names `--parallel` once.
**Priority**: should
**Source**: `batch.rs` `process_files` (`ThreadPoolBuilder`)
**Verified by**: `crates/scrape-cli/tests/accept_447_cli.rs`, `crates/scrape-cli/tests/output_hardening.rs`

### FR-CLI-020: Per-file failure isolation
WHEN a file cannot be read or queried THE SYSTEM SHALL print `<filename>: <error>` to stderr (unless `-q`), keep processing and printing the other files, and finish with exit code 2 even if others matched.
**Priority**: must
**Source**: `main.rs` `run_files`; `batch.rs` `FileResult`
**Verified by**: `cli_test.rs` `test_multi_file_errors_name_the_file_unless_quiet`, `test_nonexistent_file`; `batch.rs` `test_a_failed_file_does_not_stop_the_others`

### FR-CLI-021: Empty results in file mode
WHEN a file yields no matches THE SYSTEM SHALL still call the formatter: JSON prints a document (`[]` for a single selector) for every input that was queried, CSV keeps its header, text prints nothing (#403).
**Priority**: should
**Source**: `main.rs` `run_files`
**Verified by**: `accept_batch342_cli.rs` `test_json_without_match_prints_one_document_per_input`

### Output formats

### FR-CLI-022: Text output
WHEN the format is `text` (default) THE SYSTEM SHALL print each match's text followed by the delimiter; with a filename it prefixes `<name>: `.
**Priority**: must
**Source**: `output/text.rs` `TextOutput::format_single`
**Verified by**: `output/text.rs` `test_format_single`, `test_format_single_with_filename`

### FR-CLI-023: Text output for named selectors
WHEN named selectors are used with text output THE SYSTEM SHALL print `name: text` records in the order of the `--select` options, one per match with a value, each ending with the delimiter; line breaks inside are escaped (FR-CLI-072).
**Priority**: must
**Source**: `output/text.rs` `TextOutput::format_named`
**Verified by**: `output/text.rs` `test_format_named`

### FR-CLI-024: Colour
WHEN `--color always` is set, or `auto` with a terminal stdout, THE SYSTEM SHALL wrap filename prefixes in magenta (`\x1b[35m`) and named-selector names in cyan (`\x1b[36m`) in text output. Other formats are never coloured.
**Priority**: should
**Source**: `main.rs` `make_output`; `output/text.rs`
**Verified by**: none found

### FR-CLI-025: NUL delimiter
WHEN `-0` is set THE SYSTEM SHALL use NUL instead of newline as the terminator for text (single and named) and HTML output records.
**Priority**: must
**Source**: `args.rs` `Args::delimiter`; `output/mod.rs` `OutputContext`
**Verified by**: `cli_test.rs` `test_null_delimiter`; `output/text.rs` `test_format_single_null_delimiter`

### FR-CLI-026: JSON output
WHEN the format is `json` THE SYSTEM SHALL print one JSON document per run (per file in batch) followed by a newline: an array for a single selector, an object of arrays in `--select` order for named selectors. Each entry is an object `{attrs, html, text}` whenever markup was captured, otherwise a plain value. `attrs` keeps source order; `--json-keys` leaves keys out (FR-CLI-066) and `--each` prints records instead (FR-CLI-064). WHEN the file name is shown the document is wrapped as `{"file": <name>, "results": <document>}` (#380).
**Priority**: must
**Source**: `output/json.rs` `JsonOutput`
**Verified by**: `output/json.rs` `test_format_single_simple`, `test_format_single_with_attrs_in_source_order`, `test_an_element_is_an_object_and_a_missing_value_is_null`, `test_format_named_keeps_the_given_order`; `accept_batch342_cli.rs` `test_json_*`; `cli_test.rs` `test_json_output`, `test_named_selectors`

### FR-CLI-027: Pretty JSON
WHEN `-p` is set with JSON output THE SYSTEM SHALL pretty-print the document; the flag has no effect on other formats.
**Priority**: should
**Source**: `output/json.rs` `JsonOutput::write_json`
**Verified by**: `output/json.rs` `test_format_single_pretty`; `cli_test.rs` `test_pretty_json`

### FR-CLI-028: HTML output
WHEN the format is `html` THE SYSTEM SHALL print the outer HTML of each match followed by the delimiter. With a filename, each match is preceded by `<!-- file -->` and, for named selectors, each group by `<!-- name -->`, each comment ending with the delimiter; every run of hyphens inside names is spaced out, so that no `--` remains and a comment cannot be closed early.
**Priority**: must
**Source**: `output/html.rs` `HtmlOutput`
**Verified by**: `output/html.rs` `test_format_single_with_html`, `test_format_single_with_filename`, `test_format_named_keeps_the_group_order`; `cli_test.rs` `test_html_named_comments_end_with_the_record_delimiter`; `acceptance_272.rs` `test_html_output_stdin_prints_outer_html`, `test_html_output_files_prints_outer_html`

### FR-CLI-029: CSV output (single)
WHEN CSV is produced for a single result list (formatter level) THE SYSTEM SHALL write a `value` header (or `file,value` with a filename) and one record per match.
**Priority**: could
**Source**: `output/csv.rs` `CsvOutput::format_single`
**Verified by**: `output/csv.rs` `test_format_single`, `test_format_single_with_filename`. Not reachable from the CLI because FR-CLI-005 forbids CSV without `--select`.

### FR-CLI-030: CSV output (named)
WHEN CSV is requested with named selectors THE SYSTEM SHALL write one header per run, before the first document written, with the names in `--select` order, and one row per index up to the longest column, padding shorter columns with empty fields. WHEN file names are shown the first column is `file` (#380).
**Priority**: must
**Source**: `output/csv.rs` `CsvOutput::format_named`
**Verified by**: `output/csv.rs` `test_format_named_*`, `test_later_documents_have_no_header`; `cli_test.rs` `test_csv_named_selectors`; `accept_batch342_cli.rs` `test_csv_*`

### FR-CLI-031: Closed stdout is a normal end
WHEN the reader of stdout closes the pipe THE SYSTEM SHALL discard further output without error, print nothing to stderr, and still finish with the run's own status. Other write errors are propagated.
**Priority**: must
**Source**: `output/pipe.rs` `PipeWriter`; `main.rs` `run` (`BufWriter` around it, flushed before each per-file error so that stdout and stderr keep their order, #425), `run_repl`
**Verified by**: `output/pipe.rs` `test_nothing_reaches_a_closed_pipe_again`, `test_a_pipe_closed_at_flush_is_not_an_error`, `test_other_errors_are_passed_on`; `cli_test.rs` `test_closed_stdout_is_a_quiet_normal_end`

### Exit codes and diagnostics

### FR-CLI-032: Exit codes
THE SYSTEM SHALL exit 0 when something matched and all inputs were queried, 1 when everything was queried with no match, 2 when an input could not be read, decoded, parsed, fetched or queried (or the selector is invalid, or the options conflict), and 4 for the other validation errors from `parse_and_validate` (`ArgsError::Invalid`, which includes `-i` with several files). A conflict is rejected by clap or, where clap cannot express it, by `ArgsError::Conflict`: `--url` with files, `--strip` or `--separator` with `-o html`, and `--stream` with an `-o` other than text (#453). `--each` without `-s` is one of the exit-4 errors; the other new option conflicts exit 2. When a failure and a match coexist the code is 2.
**Priority**: must
**Source**: `main.rs` `Status`, `main`; `args.rs`
**Verified by**: `cli_test.rs` `test_no_matches` (1), `test_nonexistent_file` (2), `test_missing_selector` (4), `test_csv_requires_named_selectors` (4), `crates/scrape-cli/tests/accept_447_cli.rs`, `crates/scrape-cli/tests/accept_461_cli.rs` `test_output_format_conflicts_exit_2`

### FR-CLI-033: Quiet mode
WHEN `-q` is set THE SYSTEM SHALL suppress runtime error messages on stderr (main error and per-file errors) but SHALL NOT change exit codes; validation errors (exit 4) are still printed.
**Priority**: must
**Source**: `main.rs` `main`, `run_files`
**Verified by**: `cli_test.rs` `test_quiet_mode`, `test_quiet_invalid_selector_with_files_exits_2`, `test_multi_file_errors_name_the_file_unless_quiet`

### FR-CLI-034: Explain mode
WHEN `--explain SELECTOR` is given THE SYSTEM SHALL print `scrape_core::query::explain(selector).format()` and exit 0 without reading any input; an invalid selector yields the error text of the core once (`Error: invalid selector at line <l>, column <c>: <reason>`) and exit 2; a missing selector yields `--explain requires a selector` and exit 2.
**Priority**: must
**Source**: `main.rs` `run_explain`
**Verified by**: `cli_test.rs` `test_explain_simple_selector`, `test_explain_complex_selector`, `test_explain_invalid_selector`, `test_explain_requires_selector`, `test_explain_with_attribute_selector`, `test_explain_with_pseudo_class`, `test_explain_universal_selector`, `test_explain_descendant_combinator`, `test_explain_child_combinator`, `test_explain_adjacent_sibling`, `test_explain_multiple_classes`

### FR-CLI-035: Diagnostics through RUST_LOG
THE SYSTEM SHALL log nothing unless `RUST_LOG` enables it; logs go to stderr via `tracing`, ANSI only when stderr is a terminal; `log` records (for example from `ureq`) are not forwarded.
**Priority**: should
**Source**: `main.rs` `init_tracing`; `batch.rs` (`process_files` span)
**Verified by**: `acceptance_272.rs` `test_url_debug_log_names_host_but_not_path_or_query`

### URL fetching (feature `url`)

### FR-CLI-036: URL validation
WHEN `--url` (or `:url`) is not an absolute `http://` or `https://` URL with a host THE SYSTEM SHALL fail with `invalid URL: expected an http:// or https:// address` without echoing the input.
**Priority**: must
**Source**: `fetch.rs` `fetch_url`, `FetchError::InvalidUrl`
**Verified by**: `fetch.rs` `test_invalid_urls_are_rejected_without_echoing_them`

### FR-CLI-037: Plain GET with user agent
WHEN a URL is fetched THE SYSTEM SHALL issue a GET with header `User-Agent: scrape-cli/<crate version>` and use the body as the document.
**Priority**: must
**Source**: `fetch.rs` `FetchConfig::default`, `fetch_url`
**Verified by**: `fetch.rs` `test_fetch_config_default`; `acceptance_272.rs` `test_url_fetches_and_extracts`

### FR-CLI-038: HTTP status
WHEN the response status is 400 or above THE SYSTEM SHALL fail with `HTTP status <code>` and exit 2.
**Priority**: must
**Source**: `fetch.rs` `FetchError::Status`, `From<ureq::Error>`
**Verified by**: `acceptance_272.rs` `test_url_http_error_status_exits_2`; `fetch.rs` `test_fetch_error_display`

### FR-CLI-039: Global deadline
WHEN the request, body included, exceeds `--timeout` seconds THE SYSTEM SHALL fail with `request timed out` and exit 2. The same limit applies to `:url` in the REPL.
**Priority**: must
**Source**: `fetch.rs` `agent_config` (`timeout_global`); `main.rs` `fetch_config`, `run_repl`
**Verified by**: `acceptance_272.rs` `test_url_timeout_flag_bounds_a_slow_server`; `cli_test.rs` `test_repl_url_honors_the_timeout_flag`

### FR-CLI-040: Response size cap and page decoding
WHEN a page is fetched THE SYSTEM SHALL read the body, decompressed and not yet decoded, up to 10 MiB (10485760 bytes), and SHALL fail with `response body exceeds 10485760 bytes` beyond that; decoded text is at most 3 times as long. It SHALL take the charset from `Content-Type` whatever the content type, an empty or blank value counting as absent, and SHALL decode by the first row that applies:

| # | Condition | HTML | XML (`--xml`) |
|---|-----------|------|---------------|
| 1 | body starts with a byte order mark | BOM | BOM |
| 2 | `--encoding LABEL` known to `Encoding::for_label` | that label, as for a file | not available |
| 3 | header charset maps to the `replacement` encoding | error | error |
| 4 | header charset known | that charset | that charset; malformed bytes are an error |
| 5 | `meta` declares an encoding | `meta` | not read |
| 6 | body is valid UTF-8 | UTF-8 | UTF-8 |
| 7 | header charset present but unknown | error | error |
| 8 | otherwise | windows-1252 | error `the page is not valid UTF-8` |

An unknown `--encoding` label is ignored, and `--encoding auto` equals no option. The charset error is `unsupported charset in the Content-Type header: <label>` with the label cut to 40 characters; all decoding errors exit 2. U+FFFD appears only for bytes malformed in the chosen encoding, in HTML only. The XML declaration is not read. A header label unknown to the Encoding Standard over a valid UTF-8 body is ignored without a message, which is right for `utf8mb4` and wrong for a 7-bit encoding such as `utf-7`. The charset is the last `charset` parameter of the header, unquoted, read from its bytes, so a non-ASCII byte elsewhere in the header does not hide it (#466); each non-ASCII byte is shown as U+FFFD, also in the error. Parameters are split at each `;` outside a quoted string, and backslash escapes of a quoted value are removed (#471).
**Priority**: must
**Source**: `fetch.rs` `Page`, `FetchConfig::max_size`, `fetch_url`; `input.rs` `Markup::parse_page`, `HeaderCharset`, `PageError`
**Verified by**: `acceptance_272.rs` `test_url_body_over_limit_exits_2`; `crates/scrape-cli/tests/accept_461_cli.rs`, `crates/scrape-cli/tests/accept_461_cli_holdout.rs`

### FR-CLI-041: HTTPS stays on HTTPS
WHEN the requested URL is `https` THE SYSTEM SHALL refuse every redirect hop to a non-https address (`refused a redirect from https to a non-https address`, exit 2); an `http` URL is not restricted.
**Priority**: must
**Source**: `fetch.rs` `agent_config` (`https_only`), `FetchError::InsecureRedirect`
**Verified by**: `fetch.rs` `test_https_fetch_refuses_a_plaintext_hop`, `test_https_urls_are_requested`

### FR-CLI-042: No URL material in messages or logs
THE SYSTEM SHALL NOT include the URL, userinfo, path, query or `Location` header in error text, and SHALL log only the host. Transport errors other than I/O, TLS, host-not-found, connection-failed and too-many-redirects are shown as `transport error`; the wrapped error is not exposed as `source`.
**Priority**: must
**Source**: `fetch.rs` `FetchError`, `describe`; `fetch_url` (`debug_span!("fetch_url", host)`)
**Verified by**: `fetch.rs` `test_unlisted_errors_hide_their_message`, `test_listed_transport_errors_are_spelled_out`, `test_tls_errors_are_spelled_out`; `acceptance_272.rs` `test_url_debug_log_names_host_but_not_path_or_query`, `test_url_malformed_redirect_does_not_leak_location_into_stderr`

### FR-CLI-053: Unusable proxies are refused
The proxy is the one `ureq` picks up: the first of `ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY` (each also in lowercase) that parses. WHEN it is a SOCKS proxy and `NO_PROXY` does not exclude the host of the URL, THE SYSTEM SHALL fail before connecting with `SOCKS proxies are not supported: ...` and exit 2, without echoing the proxy value. WHEN the host is excluded THE SYSTEM SHALL fetch it directly and SHALL refuse a redirect (`refused a redirect: ...`, exit 2), because the next hop may not be excluded. WHEN the first non-empty of those variables holds a value that cannot be parsed (`ureq` would skip it) THE SYSTEM SHALL fail with `the proxy in <NAME> cannot be parsed: ...` and exit 2, without echoing the value, with the same `NO_PROXY` and redirect rules. An empty variable counts as unset. The same applies to `:url` in the REPL.
**Priority**: must
**Source**: `fetch.rs` `unparsable_proxy_variable`, `excluded_by_no_proxy`, `FetchError::UnparsableProxy`, `Route`, `FetchError::SocksProxy`, `FetchError::UnproxiedRedirect`
**Verified by**: `acceptance_272.rs` `test_url_with_a_socks_proxy_in_any_variable_is_refused`, `test_url_with_any_socks_scheme_is_refused`, `test_url_uses_the_proxy_variable_checked_first`, `test_url_of_a_no_proxy_host_is_fetched_despite_a_socks_proxy`, `test_url_of_a_no_proxy_host_does_not_redirect_past_a_socks_proxy`, `test_repl_url_reports_a_socks_proxy`, `test_url_with_an_unparsable_proxy_variable_is_refused`, `test_url_with_any_unparsable_proxy_value_is_refused`, `test_url_with_a_proxy_variable_that_is_not_unicode_is_refused`, `test_url_ignores_an_unparsable_variable_checked_after_the_proxy`, `test_url_treats_an_empty_proxy_variable_as_unset`, `test_url_of_a_no_proxy_host_is_fetched_despite_an_unparsable_variable`, `test_url_of_a_no_proxy_host_does_not_redirect_past_an_unparsable_variable`, `test_repl_url_reports_an_unparsable_proxy_variable`

### Interactive REPL

### FR-CLI-043: Session loop
WHEN `-i` is given THE SYSTEM SHALL first load the input file or `--url` document, if one is given (a load failure exits 2), then print a banner (`scrape-rs interactive mode`, a command summary, a blank line), then repeatedly print the prompt `> `, read a line from stdin, trim it, skip blank lines, record non-blank lines in the history, and stop on `:quit`/`:q` or end of input. Lines starting with `:` are commands; others are selectors. Extraction flags and `--explain` are rejected with `-i` (FR-CLI-006). The banner points to `:help` only (#478).
**Priority**: must
**Source**: `repl.rs` `Repl::run` (lines 70-101); `main.rs` `run`, `run_repl`
**Verified by**: `repl.rs` `test_run_reads_until_quit`, `test_run_stops_at_end_of_input`, `test_history_numbers_the_entered_lines`

### FR-CLI-044: REPL exit status
WHEN the REPL session ends normally THE SYSTEM SHALL exit 0 regardless of command outcomes; an I/O error on stdin (for example non-UTF-8 input) exits 2; a broken stdout pipe ends the session with 0.
**Priority**: must
**Source**: `main.rs` `run_repl`
**Verified by**: `cli_test.rs` `test_repl_input_that_is_not_utf8_exits_2`, `test_closed_stdout_is_a_quiet_normal_end`

### FR-CLI-045: `:load`
WHEN `:load <file>` is entered THE SYSTEM SHALL read the file as UTF-8, parse it, replace the current document, and print `Loaded <n> bytes of HTML`; a read error prints `Error loading file: <cause>`; no argument prints `Usage: :load <file>`.
**Priority**: must
**Source**: `repl.rs` `cmd_load`, `Repl::load`
**Verified by**: `repl.rs` `test_commands_without_argument_print_usage`, `test_count_explain_and_their_errors`, `test_reload_replaces_the_document`

### FR-CLI-046: Failed parse keeps the document
WHEN a loaded document exceeds the parser limits THE SYSTEM SHALL print `Error parsing HTML: <cause>` and keep the previously loaded document.
**Priority**: must
**Source**: `repl.rs` `Repl::load`
**Verified by**: `repl.rs` `test_load_over_max_depth_keeps_the_previous_document`; `cli_test.rs` `test_repl_load_reports_exceeded_max_depth`

### FR-CLI-047: `:url`
WHEN `:url <url>` is entered THE SYSTEM SHALL fetch under the same limits as `--url` (including `--timeout`) decode it by FR-CLI-040 without an `--encoding` label, load it, and count the bytes received in `Loaded <n> bytes`; a fetch failure prints `Error fetching URL: <cause>`, a decoding or parse failure `Error parsing HTML: <cause>` (XML: `Error parsing XML:`) and keeps the previous document; no argument prints `Usage: :url <url>`. Without feature `url` it prints `URL support not available. Compile with --features url`.
**Priority**: must
**Source**: `repl.rs` `cmd_url` (both cfg variants), `Repl::with_fetch_config`, `Repl::set_document`
**Verified by**: `repl.rs` `test_url_reports_a_failed_fetch`, `test_url_says_that_support_is_not_built_in` (cfg `not(url)`); `cli_test.rs` `test_repl_url_honors_the_timeout_flag`

### FR-CLI-048: Selector query in the REPL
WHEN a non-command line is entered with a loaded document THE SYSTEM SHALL list at most the first 10 matches as `[i] <name> <text>`, one line per match, with whitespace runs collapsed and trimmed and then the text shortened to at most 60 bytes on a char boundary, `...` included, followed by `... and N more` for the rest; no match prints `No matches found.`; an invalid selector prints `Error: <cause>`; without a document it prints `No HTML loaded. Use :load or :url first.`, without `:url` in a build without the `url` feature, as the help does (#472).
**Priority**: must
**Source**: `repl.rs` `execute_selector`, `loaded`, `truncate`
**Verified by**: `repl.rs` `test_selector_lists_at_most_ten_matches`, `test_truncate`, `test_truncate_edge_cases`, `test_truncate_with_unicode`, `test_run_reads_until_quit`, `crates/scrape-cli/tests/accept_447_cli.rs`

### FR-CLI-049: `:count`, `:explain`, `:history`
THE SYSTEM SHALL answer `:count <sel>` with `N matches` (requires a document; `Usage: :count <selector>` without argument), `:explain <sel>` with the explanation (no document needed; `Usage: :explain <selector>`), and `:history` with entries numbered from 1 in the form `{:4}: line` including the `:history` line itself.
**Priority**: should
**Source**: `repl.rs` `cmd_count`, `cmd_explain`, `print_history`
**Verified by**: `repl.rs` `test_count_explain_and_their_errors`, `test_commands_without_argument_print_usage`, `test_history_numbers_the_entered_lines`

### FR-CLI-050: `:tree`
WHEN `:tree` is entered with a loaded document THE SYSTEM SHALL print elements in pre-order, indented two spaces per depth as `name#id.class1.class2`, at most 100 element lines, then `... N more elements`; traversal uses an explicit stack so depth cannot overflow the call stack.
**Priority**: should
**Source**: `repl.rs` `cmd_tree`, `label`, `TREE_LINES`
**Verified by**: `repl.rs` `test_tree_counts_only_the_elements_past_the_cap`; `acceptance_272.rs` `test_repl_tree_prints_indented_preorder`, `test_repl_tree_is_capped_at_100_lines`

### FR-CLI-051: `:help` and unknown commands
THE SYSTEM SHALL print the command table for `:help`/`:h`, end the session for `:quit`/`:q`, and answer any other `:`-prefixed word with `Unknown command: <word>. Type :help for available commands.`; the command word is split at the first space.
**Priority**: must
**Source**: `repl.rs` `handle_command`, `print_help`
**Verified by**: `repl.rs` `test_help_lists_the_commands`, `test_run_stops_at_end_of_input`, `test_run_reads_until_quit`

### Build configuration

### FR-CLI-052: Feature `url`
THE SYSTEM SHALL gate `--url`, `--timeout`, `fetch.rs`, and REPL fetching behind Cargo feature `url` (default on, `ureq` with `rustls` and without its `charset` feature, plus `encoding_rs`); without it the flags do not exist. The CLI always enables `scrape-core` feature `full`.
**Priority**: must
**Source**: `crates/scrape-cli/Cargo.toml`; `main.rs`, `args.rs`, `repl.rs` (`cfg(feature = "url")`)
**Verified by**: `repl.rs` `test_url_says_that_support_is_not_built_in` (only when built without `url`); default-features builds run everything else

### FR-CLI-054: Text separator and stripping
WHEN `--separator S` or `--strip` is set THE SYSTEM SHALL apply `TextOptions` to text, JSON and CSV output, and SHALL reject either with `--attribute`, `-o html`, `--interactive` or `--explain` as a usage error.
**Priority**: must
**Source**: `crates/scrape-cli/src/args.rs`, `extract.rs`
**Verified by**: `crates/scrape-cli/tests/accept_365_cli.rs`

### FR-CLI-055: Input encoding
WHEN `--encoding <LABEL|auto>` is set THE SYSTEM SHALL decode files and stdin as `Soup::parse_bytes` does, write nothing about the encoding to stdout, and log file (`<stdin>`), encoding, source and `had_replacements` as a debug event on stderr. With `--url` the label takes part in FR-CLI-040 and the debug event names the input `<url>`, never the URL. It is a usage error with `--interactive`, `--explain` and `--xml`. Without it non-UTF-8 files and stdin fail as before.
**Priority**: must
**Source**: `crates/scrape-cli/src/input.rs`
**Verified by**: `crates/scrape-cli/tests/accept_364_cli.rs`, `crates/scrape-cli/tests/accept_447_cli.rs`, `crates/scrape-cli/tests/accept_461_cli.rs`, `crates/scrape-cli/tests/accept_461_cli_holdout.rs`

### FR-CLI-056: Streaming mode
WHEN `--stream` is set with `--attribute` and a positional selector THE SYSTEM SHALL print one attribute value per match, as plain text, while reading, reading the input as UTF-8 whatever `meta` declares and matching selector values decoded (FR-STRM-034). It SHALL reject `--select`, `--first`, JSON/CSV/HTML output, `--url`, `--encoding`, `--xml`, `--interactive`, `--explain` and missing `--attribute` as usage errors, exit 4 for a selector that `depends_on_tree()` and exit 2 for a selector the streaming parser does not accept; `--threads` has no effect and the 64 MiB streaming memory limit applies.
**Priority**: must
**Source**: `crates/scrape-cli/src/stream.rs`
**Verified by**: `crates/scrape-cli/tests/accept_372_cli.rs`, `crates/scrape-cli/tests/accept_447_cli.rs`

### FR-CLI-057: Streaming mode failures and closed output
WHEN `--stream` meets a byte that is not valid UTF-8 THE SYSTEM SHALL fail that input with exit 2 after printing the values before it; WHEN stdout is closed it SHALL stop reading, including further files, and exit by what was seen so far.
**Priority**: must
**Source**: `crates/scrape-cli/src/stream.rs`, `main.rs`
**Verified by**: `crates/scrape-cli/tests/cli_test.rs`, `stream.rs` unit tests

### FR-CLI-058: XML input
WHEN `--xml` is set THE SYSTEM SHALL parse files, stdin, the `--url` document and interactive documents with `Soup::parse_xml` and default limits; files and stdin MUST be UTF-8, while a fetched page is decoded by FR-CLI-040. It SHALL conflict with `--encoding`, `--stream` and `--explain` (exit 2). The HTML output of an XML document MUST NOT be inserted into an HTML page, as the CLI options page states.
**Priority**: must
**Source**: `crates/scrape-cli/src/{args,input,main,repl}.rs`
**Verified by**: `crates/scrape-cli/tests/accept_447_cli.rs`, `crates/scrape-cli/tests/accept_461_cli.rs`

### FR-CLI-059: Line editing in interactive mode
WHILE stdin and stdout are both terminals THE SYSTEM SHALL read interactive input with line editing and in-memory history (nothing written to disk); Ctrl-C starts a new line, Ctrl-D ends the session, and a pasted entry of several lines runs line by line. Otherwise the piped session behaves as FR-CLI-043.
**Priority**: should
**Source**: `crates/scrape-cli/src/repl.rs`
**Verified by**: manual PTY check

### FR-CLI-060: Control characters on a terminal
WHEN stdout is a terminal THE SYSTEM SHALL write every C0 control except tab and newline, DEL, U+0080-U+009F and the bidirectional controls U+202A-U+202E and U+2066-U+2069 that comes from content, labels, file names or interactive output as text (`\x1b`; in JSON as `\u007f` or `\u009b`, which keeps the value). Its own colour codes and record delimiters are written as they are, and pipes and files get the bytes unchanged, also with `--color always`. Diagnostics follow the same rule, judged by stderr.
**Priority**: must
**Source**: `crates/scrape-cli/src/terminal.rs`
**Verified by**: `terminal.rs` unit tests; `output/mod.rs` `test_no_format_passes_a_control_to_a_terminal`, `test_a_pipe_gets_the_bytes_unchanged`; `repl.rs` `test_a_terminal_session_shows_controls_as_text`; `tests/output_hardening.rs`; `args.rs` `test_a_usage_error_shows_the_control_characters_of_arguments`; manual PTY check

### FR-CLI-061: Bounded output memory
THE SYSTEM SHALL format one match at a time, so that memory does not grow with the total size of nested matches. WHEN files are given a worker holds at most 4 MiB of formatted output per file; larger output is formatted again while it is written.
**Priority**: must
**Source**: `crates/scrape-cli/src/extract.rs` `Results`, `main.rs` `query_file`, `output/bounded.rs`
**Verified by**: `output/mod.rs` `test_later_matches_are_not_rendered_once_writing_fails`; `output/bounded.rs` unit tests; `tests/output_hardening.rs` `test_output_too_large_to_hold_keeps_order_header_and_bytes`

### FR-CLI-062: Records with `--each`
WHEN `--each SELECTOR` is given THE SYSTEM SHALL emit one record per match, in document order, with the `-s` fields in command-line order. It SHALL require at least one `-s` (exit 4) and `-o json` or `-o csv` (exit 2), and conflict with `-a`, `--stream`, `-i`, `--explain` and `--json-keys` (exit 2). Without a record it SHALL exit 1, print no JSON and only the CSV header. A record whose fields are all missing still counts. Without `--each` the `-s` syntax is unchanged.
**Priority**: must
**Source**: `crates/scrape-cli/src/{args,records}.rs`
**Verified by**: `tests/accept_481_records*.rs`

### FR-CLI-063: Record fields
WHEN a field is `NAME=SELECTOR[@ATTR]` THE SYSTEM SHALL read the first match among the descendants of the record: its text, or attribute ATTR. The suffix is what follows the last `@` not preceded by a backslash and made only of letters, digits, `-`, `_`, `:` or `.`. The selector `:scope`, or an empty one before `@ATTR`, reads the record element itself. A missing element or attribute is a missing value. Ancestor parts of a field selector may match outside the record, as with `querySelectorAll`. Fields SHALL be matched once per document, not once per record, except selectors that may mention `:scope`, whose cost can grow quadratically with sibling combinators.
**Priority**: must
**Source**: `crates/scrape-cli/src/records.rs`
**Verified by**: `tests/accept_481_records*.rs` (differential against `Tag::find_compiled`)

### FR-CLI-064: Record output
WHEN records are printed as JSON THE SYSTEM SHALL write one object per line, keys in field order, `null` for a missing value, wrapped as `{"file":..,"record":{..}}` when the file name is shown; `-p` indents. As CSV it SHALL write the field names as the header, `file` first when shown, one row per record and an empty cell for a missing value. `-1` and `--limit` count records; `--strip`, `--separator` and `--exclude` apply to text fields.
**Priority**: must
**Source**: `crates/scrape-cli/src/output/{record,csv}.rs`
**Verified by**: `tests/accept_481_records*.rs`

### FR-CLI-065: Match limit
WHEN `--limit N` (N at least 1) is set THE SYSTEM SHALL return at most N matches per selector and input. It SHALL conflict with `-1`, `--stream`, `-i` and `--explain`.
**Priority**: should
**Source**: `crates/scrape-cli/src/args.rs`, `extract.rs`
**Verified by**: `tests/accept_482_485_output_size*.rs`

### FR-CLI-066: JSON key selection
WHEN `--json-keys LIST` (a comma separated subset of `attrs`, `html`, `text`) is set THE SYSTEM SHALL print only those keys, in the order attrs, html, text, and SHALL NOT compute the others. It requires `-o json` and conflicts with `--each`, `-i`, `--explain`; `-a` with a list that has neither `text` nor `attrs` is refused (exit 2).
**Priority**: should
**Source**: `crates/scrape-cli/src/args.rs`, `output/json.rs`
**Verified by**: `tests/accept_482_485_output_size*.rs`

### FR-CLI-067: Excluding text
WHEN `--exclude SELECTOR` is set THE SYSTEM SHALL leave the text of matching descendants out; the matched element itself is never excluded and `html` is unchanged. An invalid selector exits 2 before any input is read. It SHALL conflict with `-a`, `-o html`, `--stream`, `-i` and `--explain`. An exclusion that matches nothing gives the text `Tag::text_with` would give.
**Priority**: should
**Source**: `crates/scrape-cli/src/document.rs`
**Verified by**: `tests/accept_482_485_output_size*.rs`

### FR-CLI-068: Absolute URLs
WHERE feature `url`, WHEN `--absolute-urls` is set THE SYSTEM SHALL resolve `action`, `background`, `cite`, `data`, `formaction`, `href`, `longdesc`, `manifest`, `poster` and `src` (names compared ignoring ASCII case) in `-a` output, record attributes and JSON `attrs`. The base is the first `<base href>` of HTML (not one in SVG or MathML) resolved against the final `--url` address or `--base-url`, else that address; the `href` of a `base` element is resolved against the address. A base longer than 8 KiB is not used, and user info of the base never appears in output. Values that cannot be resolved, `srcset` and markup stay as written. It SHALL conflict with `--stream`, `-o html`, `-i`, `--explain` and with a run that prints no attribute. `--base-url URL` needs `--absolute-urls` and conflicts with `--url`.
**Priority**: should
**Source**: `crates/scrape-cli/src/urls.rs`, `args.rs`
**Verified by**: `tests/accept_484_urls*.rs`, `tests/cli_urls_and_selectors.rs`

### FR-CLI-069: Error format
WHEN `--error-format json` is set THE SYSTEM SHALL write each error as one JSON object per line on stderr with `kind` (`usage`, `selector`, `input`, `fetch`, `limit`, `output`), `message` and, when known, `file`, `column` and `hint`, clap usage errors included. `-q` silences what it silences with text errors. No message holds the URL.
**Priority**: should
**Source**: `crates/scrape-cli/src/failure.rs`, `args.rs`
**Verified by**: `tests/accept_483_errors*.rs`

### FR-CLI-070: Hints for idioms that are not CSS
WHEN a rejected selector uses `::text`, `::attr(x)` or `:contains()`, or starts with `/` (XPath), THE SYSTEM SHALL add a hint naming the replacement, in text and JSON errors.
**Priority**: could
**Source**: `crates/scrape-cli/src/failure.rs`
**Verified by**: `failure.rs` `test_common_idioms_get_a_hint`

### FR-CLI-071: Formula escaping in CSV
WHEN `--escape-formulas` is set (it needs `-o csv`) THE SYSTEM SHALL prefix `'` to every cell, header and file name included, that a spreadsheet may read as a formula: at the start of the cell and after each `;`, CR or LF inside it, a sign `=`, `+`, `-`, `@` or its full-width form, or a tab, also behind quotes, NUL, a byte order mark or (for signs) spaces; and a leading CR or LF. It is off by default because it changes values such as `-5`. The documentation SHALL say to import the file as comma separated; splitting at a tab or `|` is not covered.
**Priority**: should
**Source**: `crates/scrape-cli/src/output/csv.rs`
**Verified by**: `output/csv.rs` unit tests; `tests/accept_output_values*.rs`

### FR-CLI-072: Line breaks in labelled text lines
WHEN text lines carry a label (`-s` or a shown file name) and end with newline THE SYSTEM SHALL write LF, CR, VT, FF, U+001C to U+001E, U+0085, U+2028 and U+2029 in labels and values escaped, on pipes too. Backslashes are not escaped. Unlabelled lines and `-0` output are unchanged.
**Priority**: must
**Source**: `crates/scrape-cli/src/output/text.rs`
**Verified by**: `tests/accept_output_values*.rs`, `tests/output_hardening.rs`

## 4 Non-Functional Requirements

### NFR-PERF-CLI-001: Parallel batch
Multiple files SHALL be processed with rayon in parallel; thread count controlled by `-j`. Source `batch.rs`. No benchmark in `crates/scrape-cli`; `cli_test.rs` `test_large_document_performance` and `test_very_large_document` are smoke tests only.

### NFR-PERF-CLI-002: Selectors compiled once
Selector compilation SHALL happen once per run, not per file (`Query` shared by reference across threads). Source `extract.rs`, `main.rs` `run`.

### NFR-SEC-CLI-001: No secret leakage from URLs
Errors and logs SHALL never contain the URL, query, userinfo or redirect `Location`. Verified by the tests in FR-CLI-042.

### NFR-SEC-CLI-002: No HTTPS downgrade
An `https` request SHALL NOT follow redirects to plaintext (FR-CLI-041).

### NFR-SEC-CLI-003: Bounded network consumption
The body is capped at 10 MiB after decompression and before charset decoding, and wall time at `--timeout` (max 86400 s). Redirect count is the `ureq` default (not set in code).

### NFR-SEC-CLI-004: Comment injection in HTML output
Filenames and selector names written into `<!-- -->` comments SHALL contain no `--` (CHANGELOG 0.1.x "HTML comment escaping"). Verified by `output/html.rs` `test_a_name_cannot_close_its_comment`.

### NFR-SEC-CLI-005: PQC status of TLS
TLS comes from `ureq` with `rustls` 0.23.49 and the `aws-lc-rs` provider; `ring` is not in the dependency graph. The client offers `X25519MLKEM768` first (the `rustls` default), falls back to a classical group when the server has no hybrid support, and verifies classical (RSA or ECDSA) server certificates.

> [!warning] PQC gap (#310)
> Server authentication has no post-quantum protection because Web PKI issues no ML-DSA certificates, and key exchange is classical with peers without hybrid support. Tracked in #310; keep open until removed.

### NFR-USE-CLI-001: Pipe-friendly
Closed stdout SHALL be a quiet normal end (FR-CLI-031); NUL delimiting is available for `xargs -0`; stdout carries only results, diagnostics go to stderr.

### NFR-USE-CLI-002: Stable exit-code contract
Exit codes 0/1/2/4 (FR-CLI-032) are part of the public interface and documented in `crates/scrape-cli/README.md`.

### NFR-REL-CLI-001: Partial failure is visible
A failed input SHALL always raise the exit code to 2 even when other inputs matched (CHANGELOG #333).

### NFR-COM-CLI-001: Output shape consistency
JSON and HTML capture the same fields for stdin, files, URL, single and named queries (CHANGELOG #321; FR-CLI-014).

### NFR-MNT-CLI-001: Lint policy
`[lints] workspace = true`: `unsafe_code = deny`, `missing_docs = warn`, clippy pedantic and nursery, `unwrap_used`/`expect_used` warned (tests use `unwrap`). Suppressions use `#[expect(..., reason)]` (`args.rs`, `main.rs`, `repl.rs`).

### NFR-POR-CLI-001: Platforms
Release binaries are built for 5 targets (CLAUDE.md). `PipeWriter` and tests use `std::io::pipe`; MSRV is 1.100 (workspace `rust-version`).

## 5 Data Model

| Type | File | Description |
|------|------|-------------|
| `Args` | `args.rs` | Parsed flags: `selector: Option<String>`, `files: Vec<PathBuf>`, `selects: Vec<String>`, `named: Vec<NamedSelector>`, `output`, `attribute`, `first`, `color`, `pretty`, `null`, `quiet`, `parallel: Option<usize>`, `with_filename`, `no_filename`, `url: Option<String>` and `timeout: u64` (feature `url`), `interactive`, `explain` |
| `NamedSelector` | `args.rs` | `name`, `selector` of one `--select` |
| `OutputContext<'a>` | `output/mod.rs` | `filename: Option<&str>`, `delimiter: u8`, `first_document: bool` |
| `OutputFormat` | `args.rs` | `Text` (default), `Json`, `Html`, `Csv` |
| `ColorMode` | `args.rs` | `Auto` (default), `Always`, `Never` |
| `Status` | `main.rs` | `Matched` (0), `NoMatch` (1), `Failed` (2) |
| `Failure` | `failure.rs` | one variant per error `kind` |
| `RecordQuery`, `Records` | `records.rs` | compiled `--each` selector and non-empty fields; a run with its format and limit |
| `Query` | `extract.rs` | `Single(CompiledSelector)` or `Named(Vec<(String, CompiledSelector)>)` |
| `Capture` | `extract.rs` | `Text` or `Markup` |
| `Extractor<'a>` | `extract.rs` | `query`, `attribute: Option<&str>`, `first_only`, `capture` |
| `Extraction` | `extract.rs` | `attrs: Option<OrderedAttributes>`, `html: Option<String>`, `text: Option<String>` (`None` without the `-a` attribute); serialized with `attrs`/`html` skipped when `None` |
| `Matches` | `extract.rs` | `Single(Vec<Extraction>)` or `Named(Vec<(String, Vec<Extraction>)>)` |
| `FileResult` | `batch.rs` | `filename: String`, `result: anyhow::Result<Matches>` |
| `Output` (trait) | `output/mod.rs` | `format_single`, `format_named`, default `format` dispatching on `Matches` |
| `TextOutput`, `JsonOutput`, `HtmlOutput`, `CsvOutput` | `output/*.rs` | Formatters; `PipeWriter<W>` wraps stdout |
| `FetchConfig` | `fetch.rs` | `timeout` (30 s), `user_agent`, `max_size` (10 MiB) |
| `Page` | `fetch.rs` | `body: Vec<u8>`, `charset: Option<String>`: a response before decoding (feature `url`) |
| `PageError` | `input.rs` | `UnsupportedCharset(String)`, `Malformed(&'static str)`, `Parse(ParseError)` (feature `url`) |
| `ArgsError` | `args.rs` | `Conflict(&'static str)` (exit 2), `Invalid(String)` (exit 4) |
| `FetchError` | `fetch.rs` | `Status(u16)`, `Timeout`, `InvalidUrl`, `InsecureRedirect`, `SocksProxy`, `UnparsableProxy(&str)`, `UnproxiedRedirect`, `TooLarge{max}`, `Transport(ureq::Error)` |
| `Repl` | `repl.rs` | `soup: Option<Soup>`, `history: Vec<String>`, `fetch: FetchConfig` (feature `url`) |
| `Flow` | `repl.rs` | `Continue`, `Quit` |

## 6 Edge Cases and Error Handling

| Case | Behaviour | Exit | Test |
|------|-----------|------|------|
| No selector, no `--select` | `Error: Either <SELECTOR> or --select must be provided` | 4 | `test_missing_selector` |
| `-o csv` without `-s` | validation error | 4 | `test_csv_requires_named_selectors` |
| `--each` without `-s` | validation error | 4 | `accept_481_records.rs` |
| `--each` with `-o text` or `-o html` | rejected | 2 | `accept_481_records.rs` |
| `--each` with no record | nothing in JSON, header in CSV | 1 | `accept_481_records.rs` |
| `-s foo` (no `=`) | `Invalid --select format` | 4 | `test_select_without_equals_exits_4` |
| Repeated `--select` name | `Duplicate --select name` | 4 | `test_select_duplicate_name_exits_4` |
| `--url` with files | rejected, no stdout | 2 | `test_url_conflicts_with_files` |
| `--strip`/`--separator` with `-o html`, `--stream` with another `-o` | rejected | 2 | `test_output_format_conflicts_exit_2` |
| Header charset that cannot decode the page | `unsupported charset in the Content-Type header: ...` | 2 | `test_url_replacement_charset_fails_in_html_and_xml` |
| XML page malformed in its encoding | `the page is not valid <encoding>` | 2 | `test_url_xml_bytes_malformed_in_the_header_charset_exit_2` |
| `--timeout 86401` / overflow | clap range error | 2 | `test_oversized_timeout_is_rejected` |
| Invalid selector | `Invalid CSS selector '...'` once | 2 | `test_invalid_selector_with_files_exits_2_and_is_reported_once` |
| Missing file | `<file>: <io error>` | 2 | `test_nonexistent_file` |
| Good plus missing file | good output printed, error on stderr | 2 | `test_multi_file_errors_name_the_file_unless_quiet` |
| Document deeper than 512 | `maximum nesting depth of 512 exceeded` | 2 | `test_exceeding_max_depth_is_reported_for_stdin` |
| No matches (stdin, text) | empty stdout | 1 | `test_no_matches` |
| No matches (JSON, any input) | `[]` per input | 1 | `test_json_without_match_prints_one_document_per_input` |
| Attribute absent on every match with `-a` | nothing in text, `null` in JSON | 1 | `test_attribute_absent_everywhere_exits_1` |
| `-i` with a missing file | `Error: <file>: <io error>` | 2 | `test_interactive_load_failure_exits_2` |
| Closed stdout | silent | status of the run | `test_closed_stdout_is_a_quiet_normal_end` |
| HTTP 4xx/5xx | `HTTP status N` | 2 | `test_url_http_error_status_exits_2` |
| Body over 10 MiB | `response body exceeds ...` | 2 | `test_url_body_over_limit_exits_2` |
| Slow server | `request timed out` | 2 | `test_url_timeout_flag_bounds_a_slow_server` |
| https redirects to http | refused | 2 | `test_https_fetch_refuses_a_plaintext_hop` |
| SOCKS proxy configured, host not in `NO_PROXY` | `SOCKS proxies are not supported` | 2 | `test_url_with_a_socks_proxy_in_any_variable_is_refused` |
| Non-UTF-8 REPL stdin | I/O error `stream did not contain valid UTF-8` | 2 | `test_repl_input_that_is_not_utf8_exits_2` |
| REPL command before load | `No HTML loaded. Use :load or :url first.` | 0 | `test_run_reads_until_quit` |
| REPL load over depth | error printed, old document kept | 0 | `test_load_over_max_depth_keeps_the_previous_document` |
| Unicode text | handled as UTF-8 | 0 | `test_selector_with_unicode_content` |

## 7 Success Criteria

- SC-CLI-001: Every documented exit code (0/1/2/4) is reproduced by at least one integration test (met: `test_basic_extraction`, `test_no_matches`, `test_nonexistent_file`, `test_missing_selector`).
- SC-CLI-002: For `-o json` and `-o html` all input paths (stdin, files, URL) yield the same per-match fields (met by FR-CLI-014 tests).
- SC-CLI-003: No integration test observes a URL, token or `Location` value in stderr (met, FR-CLI-042).
- SC-CLI-004: A closed stdout produces empty stderr for text, JSON, HTML, CSV, explain and REPL (met, `test_closed_stdout_is_a_quiet_normal_end`).
- SC-CLI-005: Every README claim maps to code or is recorded in section 9 (this document).

## 8 Agent Boundaries

**Always**
- Keep exit codes 0/1/2/4 and the stderr/stdout split.
- Keep URL material out of error text and logs.
- Document breaking CLI changes in `CHANGELOG.md`; the CLI is pre-1.0 (0.4.0).
- Run `mise run fmt:check && mise run lint:clippy && mise run test:rust` before a PR; the `url` feature is default, test both.

**Ask first**
- Adding or renaming flags, changing default output shape, changing which exit code a condition maps to.
- Changing the fetch limits (10 MiB, redirect policy) or adding fetch features (headers, proxies).
- Editing `crates/scrape-cli/README.md` (owned by the tech-writer agent).

**Never**
- Print URLs, credentials or `Location` values.
- Follow https to http redirects.
- Add `unwrap`/`expect`/`unsafe` to non-test code; use `#[allow]` instead of `#[expect(.., reason)]`.
- Make the CLI depend on a binding crate.

## 9 Open Questions

> [!note] OQ-CLI-001, OQ-CLI-002, OQ-CLI-003
> Resolved by #380 and #403 (FR-CLI-021, FR-CLI-023, FR-CLI-026, FR-CLI-030).

> [!note] OQ-CLI-004
> Resolved by #453 (FR-CLI-007, FR-CLI-032): conflicting options exit 2.

> [!question] OQ-CLI-005 README CSV example shows quoted values
> README shows `"Product A","$10.00"`; the `csv` crate writes unquoted fields unless needed. Severity: low (docs).

> [!question] OQ-CLI-006 Project rules mention nonexistent flags
> `.claude/rules/continuous-improvement.md` suggests `--streaming` and `--batch`; neither exists in `args.rs` (the streaming flag is `--stream`, FR-CLI-056). Severity: low (docs).

> [!question] OQ-CLI-007 Empty selector names
> `=sel` (empty name) is accepted. Duplicate names are rejected since #379. Severity: low.

> [!note] OQ-CLI-008
> Resolved: files and stdin require UTF-8 unless `--encoding` is given (FR-CLI-055); fetched pages are decoded by their encoding (FR-CLI-040, #461-#464).

> [!question] OQ-CLI-009 `--timeout 0`
> The range allows 0; resulting `Duration::ZERO` global deadline behaviour is not tested or documented. [NEEDS CLARIFICATION]

> [!question] OQ-CLI-010 Stdin with no input blocks
> With no files and no `--url`, the tool reads stdin even from a terminal, without hint. Severity: low.

> [!question] OQ-CLI-011 Validation bypass with `-i` / `--explain`
> `--explain` with `--select` moves the positional selector into `files` (the shift runs before the early return) so `--explain` then reports "requires a selector". For `-i` this is resolved by #408. Severity: low.

> [!note] OQ-CLI-012 REPL banner
> Resolved by #478: the banner points to `:help`. Original finding:
> The banner lists `:load, :url, :explain, :history, :help, :quit` but omits `:count` and `:tree`, which `:help` and README document partly (README mentions `:tree` only). `repl.rs` line 74.

> [!note] OQ-CLI-013 README performance claims
> Resolved by #479: unmeasured figures were removed. Original finding:
> "10-50x faster" and "50-70% memory reduction" in the CLI README have no benchmark in this crate. Severity: low (docs).

> [!question] OQ-CLI-014 Redirect limit and proxy behaviour are implicit
> `fetch.rs` leaves redirect count and environment proxy detection to `ureq` defaults; the redirect count is not documented or tested (SOCKS and unparsable values are FR-CLI-053). The TLS PQC status is recorded in NFR-SEC-CLI-005.

> [!note] OQ-CLI-015
> Resolved by FR-CLI-019: `-j 0` means one thread per core, values above 1024 are rejected.

## 10 See Also

- [[plan]] and [[tasks]]
- [[../soup-api/spec]] (`Soup`, `SoupConfig`, parser limits), [[../query/spec]] (`CompiledSelector`, `explain`)
- `crates/scrape-cli/README.md`, `CHANGELOG.md` `[0.3.0]`, `.claude/rules/continuous-improvement.md`
