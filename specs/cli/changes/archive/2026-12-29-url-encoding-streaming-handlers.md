---
tags: [sdd, delta, cli]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# cli: url-encoding-streaming-handlers

Issues #453-#459 and #461-#464.

## MODIFIED

### FR-CLI-007: `--url` excludes files

**Old**: WHEN `--url` is combined with input files THE SYSTEM SHALL reject the invocation with exit code 2, a message containing "cannot be used with" and no stdout, whether clap parsed the input as FILES or as the selector (`ArgsError::UrlWithFiles`).

**New**: WHEN `--url` is combined with input files THE SYSTEM SHALL reject the invocation with exit code 2, a message containing "cannot be used with" and no stdout, whether clap parsed the input as FILES or as the selector (`ArgsError::Conflict`).

### FR-CLI-032: Exit codes

**Old**: THE SYSTEM SHALL exit 0 when something matched and all inputs were queried, 1 when everything was queried with no match, 2 when an input could not be read, parsed, fetched or queried (or the selector is invalid, or clap rejects usage, or `--url` is combined with files), and 4 for the other validation errors from `parse_and_validate` (`ArgsError::Invalid`). When a failure and a match coexist the code is 2.

**New**: THE SYSTEM SHALL exit 0 when something matched and all inputs were queried, 1 when everything was queried with no match, 2 when an input could not be read, decoded, parsed, fetched or queried (or the selector is invalid, or the options conflict), and 4 for the other validation errors from `parse_and_validate` (`ArgsError::Invalid`, which includes `-i` with several files). A conflict is rejected by clap or, where clap cannot express it, by `ArgsError::Conflict`: `--url` with files, `--strip` or `--separator` with `-o html`, and `--stream` with an `-o` other than text (#453). When a failure and a match coexist the code is 2.

### FR-CLI-040: Response size cap and page decoding

**Old**: WHEN the body, decompressed and converted to UTF-8, exceeds 10 MiB (10485760 bytes) THE SYSTEM SHALL fail with `response body exceeds 10485760 bytes`. A `text/*` body is decoded by a supported `charset` of `Content-Type` and otherwise read as UTF-8 with invalid bytes replaced; any other body that is not UTF-8 SHALL fail with exit 2.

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

An unknown `--encoding` label is ignored, and `--encoding auto` equals no option. The charset error is `unsupported charset in the Content-Type header: <label>` with the label cut to 40 characters; all decoding errors exit 2. U+FFFD appears only for bytes malformed in the chosen encoding, in HTML only. The XML declaration is not read. A header label unknown to the Encoding Standard over a valid UTF-8 body is ignored without a message, which is right for `utf8mb4` and wrong for a 7-bit encoding such as `utf-7`. A `Content-Type` value with a non-ASCII byte yields no charset (#466).

### FR-CLI-047: `:url`

**Old**: WHEN `:url <url>` is entered THE SYSTEM SHALL fetch under the same limits as `--url` (including `--timeout`) and load the body; failure prints `Error fetching URL: <cause>`; no argument prints `Usage: :url <url>`. Without feature `url` it prints `URL support not available. Compile with --features url`.

**New**: WHEN `:url <url>` is entered THE SYSTEM SHALL fetch under the same limits as `--url` (including `--timeout`) decode it by FR-CLI-040 without an `--encoding` label, load it, and count the bytes received in `Loaded <n> bytes`; a fetch failure prints `Error fetching URL: <cause>`, a decoding or parse failure `Error parsing HTML: <cause>` (XML: `Error parsing XML:`) and keeps the previous document; no argument prints `Usage: :url <url>`. Without feature `url` it prints `URL support not available. Compile with --features url`.

### FR-CLI-052: Feature `url`

**Old**: THE SYSTEM SHALL gate `--url`, `--timeout`, `fetch.rs`, and REPL fetching behind Cargo feature `url` (default on, `ureq` with `rustls`); without it the flags do not exist. The CLI always enables `scrape-core` feature `full`.

**New**: THE SYSTEM SHALL gate `--url`, `--timeout`, `fetch.rs`, and REPL fetching behind Cargo feature `url` (default on, `ureq` with `rustls` and without its `charset` feature, plus `encoding_rs`); without it the flags do not exist. The CLI always enables `scrape-core` feature `full`.

### FR-CLI-055: Input encoding

**Old**: WHEN `--encoding <LABEL|auto>` is set THE SYSTEM SHALL decode files and stdin as `Soup::parse_bytes` does, write nothing about the encoding to stdout, and log file (`<stdin>`), encoding, source and `had_replacements` as a debug event on stderr. It is a usage error with `--url`, `--interactive`, `--explain` and `--xml`. Without it non-UTF-8 input fails as before.

**New**: WHEN `--encoding <LABEL|auto>` is set THE SYSTEM SHALL decode files and stdin as `Soup::parse_bytes` does, write nothing about the encoding to stdout, and log file (`<stdin>`), encoding, source and `had_replacements` as a debug event on stderr. With `--url` the label takes part in FR-CLI-040 and the debug event names the input `<url>`, never the URL. It is a usage error with `--interactive`, `--explain` and `--xml`. Without it non-UTF-8 files and stdin fail as before.

### FR-CLI-058: XML input

**Old**: WHEN `--xml` is set THE SYSTEM SHALL parse files, stdin, the `--url` document and interactive documents with `Soup::parse_xml` and default limits; files and stdin MUST be UTF-8. It SHALL conflict with `--encoding`, `--stream` and `--explain` (exit 2). The HTML output of an XML document MUST NOT be inserted into an HTML page, as the CLI options page states.

**New**: WHEN `--xml` is set THE SYSTEM SHALL parse files, stdin, the `--url` document and interactive documents with `Soup::parse_xml` and default limits; files and stdin MUST be UTF-8, while a fetched page is decoded by FR-CLI-040. It SHALL conflict with `--encoding`, `--stream` and `--explain` (exit 2). The HTML output of an XML document MUST NOT be inserted into an HTML page, as the CLI options page states.

## Deviations

- The decoding table replaced the planned `for_label_no_replacement` rule: a charset that maps to the `replacement` encoding always fails unless a BOM or `--encoding` decides (critic S1).

- `--help` names `--url` under `--encoding` and `--xml` only in builds with feature `url`.

- Known limits filed: #466 (non-ASCII byte in `Content-Type` drops the charset), #468 (`-i` help names URL without the feature).
