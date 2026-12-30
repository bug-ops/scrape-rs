---
tags: [sdd, delta, cli]
created: 2026-12-30
status: merged
related: ["[[../../spec]]"]
---

# cli: gated-release-cli-records

## ADDED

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

## MODIFIED

### FR-CLI-013: First match only

**Old**: WHEN `-1` is set THE SYSTEM SHALL return at most one match per selector (`Soup::find_compiled`), for named selectors one per name.

**New**: WHEN `-1` is set THE SYSTEM SHALL return at most one match per selector for named selectors one per name, and with `--each` at most one record (the same limit as `--limit 1`).

### FR-CLI-023: Text output for named selectors

**Old**: WHEN named selectors are used with text output THE SYSTEM SHALL print `name: text` records in the order of the `--select` options, one per match with a value, each ending with the delimiter.

**New**: WHEN named selectors are used with text output THE SYSTEM SHALL print `name: text` records in the order of the `--select` options, one per match with a value, each ending with the delimiter; line breaks inside are escaped (FR-CLI-072).

### FR-CLI-026: JSON output

**Old**: WHEN the format is `json` THE SYSTEM SHALL print one JSON document per run (per file in batch) followed by a newline: an array for a single selector, an object of arrays in `--select` order for named selectors. Each entry is an object `{attrs, html, text}` whenever markup was captured, otherwise a plain value. `attrs` keeps source order. WHEN the file name is shown the document is wrapped as `{"file": <name>, "results": <document>}` (#380).

**New**: WHEN the format is `json` THE SYSTEM SHALL print one JSON document per run (per file in batch) followed by a newline: an array for a single selector, an object of arrays in `--select` order for named selectors. Each entry is an object `{attrs, html, text}` whenever markup was captured, otherwise a plain value. `attrs` keeps source order; `--json-keys` leaves keys out (FR-CLI-066) and `--each` prints records instead (FR-CLI-064). WHEN the file name is shown the document is wrapped as `{"file": <name>, "results": <document>}` (#380).

### FR-CLI-032: Exit codes

**Old**: THE SYSTEM SHALL exit 0 when something matched and all inputs were queried, 1 when everything was queried with no match, 2 when an input could not be read, decoded, parsed, fetched or queried (or the selector is invalid, or the options conflict), and 4 for the other validation errors from `parse_and_validate` (`ArgsError::Invalid`, which includes `-i` with several files). A conflict is rejected by clap or, where clap cannot express it, by `ArgsError::Conflict`: `--url` with files, `--strip` or `--separator` with `-o html`, and `--stream` with an `-o` other than text (#453). When a failure and a match coexist the code is 2.

**New**: THE SYSTEM SHALL exit 0 when something matched and all inputs were queried, 1 when everything was queried with no match, 2 when an input could not be read, decoded, parsed, fetched or queried (or the selector is invalid, or the options conflict), and 4 for the other validation errors from `parse_and_validate` (`ArgsError::Invalid`, which includes `-i` with several files). A conflict is rejected by clap or, where clap cannot express it, by `ArgsError::Conflict`: `--url` with files, `--strip` or `--separator` with `-o html`, and `--stream` with an `-o` other than text (#453). `--each` without `-s` is one of the exit-4 errors; the other new option conflicts exit 2. When a failure and a match coexist the code is 2.

### FR-CLI-040: Response size cap and page decoding

**Old**: WHEN a page is fetched THE SYSTEM SHALL read the body, decompressed and not yet decoded, up to 10 MiB (10485760 bytes), and SHALL fail with `response body exceeds 10485760 bytes` beyond that; decoded text is at most 3 times as long. It SHALL take the charset from `Content-Type` whatever the content type, an empty or blank value counting as absent, and SHALL decode by the first row that applies:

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

An unknown `--encoding` label is ignored, and `--encoding auto` equals no option. The charset error is `unsupported charset in the Content-Type header: <label>` with the label cut to 40 characters; all decoding errors exit 2. U+FFFD appears only for bytes malformed in the chosen encoding, in HTML only. The XML declaration is not read. A header label unknown to the Encoding Standard over a valid UTF-8 body is ignored without a message, which is right for `utf8mb4` and wrong for a 7-bit encoding such as `utf-7`. The charset is the last `charset` parameter of the header, unquoted, read from its bytes, so a non-ASCII byte elsewhere in the header does not hide it (#466); each non-ASCII byte is shown as U+FFFD, also in the error. A `;` inside a quoted parameter value splits it (#471).

**New**: WHEN a page is fetched THE SYSTEM SHALL read the body, decompressed and not yet decoded, up to 10 MiB (10485760 bytes), and SHALL fail with `response body exceeds 10485760 bytes` beyond that; decoded text is at most 3 times as long. It SHALL take the charset from `Content-Type` whatever the content type, an empty or blank value counting as absent, and SHALL decode by the first row that applies:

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

### FR-CLI-043: Session loop

**Old**: WHEN `-i` is given THE SYSTEM SHALL first load the input file or `--url` document, if one is given (a load failure exits 2), then print a banner (`scrape-rs interactive mode`, a command summary, a blank line), then repeatedly print the prompt `> `, read a line from stdin, trim it, skip blank lines, record non-blank lines in the history, and stop on `:quit`/`:q` or end of input. Lines starting with `:` are commands; others are selectors. Extraction flags and `--explain` are rejected with `-i` (FR-CLI-006).

**New**: WHEN `-i` is given THE SYSTEM SHALL first load the input file or `--url` document, if one is given (a load failure exits 2), then print a banner (`scrape-rs interactive mode`, a command summary, a blank line), then repeatedly print the prompt `> `, read a line from stdin, trim it, skip blank lines, record non-blank lines in the history, and stop on `:quit`/`:q` or end of input. Lines starting with `:` are commands; others are selectors. Extraction flags and `--explain` are rejected with `-i` (FR-CLI-006). The banner points to `:help` only (#478).

### FR-CLI-048: Selector query in the REPL

**Old**: WHEN a non-command line is entered with a loaded document THE SYSTEM SHALL list at most the first 10 matches as `[i] <name> <text>`, one line per match, with whitespace runs collapsed and trimmed and then the text shortened to at most 60 bytes on a char boundary, `...` included, followed by `... and N more` for the rest; no match prints `No matches found.`; an invalid selector prints `Error: <cause>`; without a document it prints `No HTML loaded. Use :load or :url first.`

**New**: WHEN a non-command line is entered with a loaded document THE SYSTEM SHALL list at most the first 10 matches as `[i] <name> <text>`, one line per match, with whitespace runs collapsed and trimmed and then the text shortened to at most 60 bytes on a char boundary, `...` included, followed by `... and N more` for the rest; no match prints `No matches found.`; an invalid selector prints `Error: <cause>`; without a document it prints `No HTML loaded. Use :load or :url first.`, without `:url` in a build without the `url` feature, as the help does (#472).

### FR-CLI-060: Control characters on a terminal

**Old**: WHEN stdout is a terminal THE SYSTEM SHALL write every C0 control except tab and newline, DEL and U+0080-U+009F that comes from content, labels, file names or interactive output as text (`\x1b`; in JSON as `\u007f` or `\u009b`, which keeps the value). Its own colour codes and record delimiters are written as they are, and pipes and files get the bytes unchanged, also with `--color always`. Diagnostics follow the same rule, judged by stderr.

**New**: WHEN stdout is a terminal THE SYSTEM SHALL write every C0 control except tab and newline, DEL, U+0080-U+009F and the bidirectional controls U+202A-U+202E and U+2066-U+2069 that comes from content, labels, file names or interactive output as text (`\x1b`; in JSON as `\u007f` or `\u009b`, which keeps the value). Its own colour codes and record delimiters are written as they are, and pipes and files get the bytes unchanged, also with `--color always`. Diagnostics follow the same rule, judged by stderr.

## Deviations

- Test `tests/output_hardening.rs`: one expectation now has `\r` escaped in a labelled line (FR-CLI-072).
- Line-break escaping on pipes is a breaking change, approved by the user.
- Known limitation: worker and terminal failures can report the wrong `kind` (#494).
