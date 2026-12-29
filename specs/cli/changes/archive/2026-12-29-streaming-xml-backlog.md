---
tags: [sdd, delta, cli]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# cli: streaming-xml-backlog

## ADDED

### FR-CLI-058: XML input
WHEN `--xml` is set THE SYSTEM SHALL parse files, stdin, the `--url` document and interactive documents with `Soup::parse_xml` and default limits; files and stdin MUST be UTF-8. It SHALL conflict with `--encoding`, `--stream` and `--explain` (exit 2). The HTML output of an XML document MUST NOT be inserted into an HTML page, as the CLI options page states.
**Priority**: must
**Source**: `crates/scrape-cli/src/{args,input,main,repl}.rs`
**Verified by**: `crates/scrape-cli/tests/accept_447_cli.rs`

### FR-CLI-059: Line editing in interactive mode
WHILE stdin and stdout are both terminals THE SYSTEM SHALL read interactive input with line editing and in-memory history (nothing written to disk); Ctrl-C starts a new line, Ctrl-D ends the session, and a pasted entry of several lines runs line by line. Otherwise the piped session behaves as FR-CLI-043.
**Priority**: should
**Source**: `crates/scrape-cli/src/repl.rs`
**Verified by**: manual PTY check

## MODIFIED

### FR-CLI-007: `--url` excludes files

**Old**: WHEN `--url` is combined with input files THE SYSTEM SHALL reject the invocation with a message containing "cannot be used with" and no stdout. Clap rejects the combination when files were parsed as FILES; a second check in `parse_and_validate` covers an input that was parsed as the selector.

**New**: WHEN `--url` is combined with input files THE SYSTEM SHALL reject the invocation with exit code 2, a message containing "cannot be used with" and no stdout, whether clap parsed the input as FILES or as the selector (`ArgsError::UrlWithFiles`).

### FR-CLI-019: Thread count

**Old**: WHEN `-j N` is set THE SYSTEM SHALL run the batch on a rayon pool of N threads scoped to the call; otherwise on the global pool. A pool that cannot be built is a run error.

**New**: WHEN `-j N` is set THE SYSTEM SHALL accept 0 to 1024 (0 means one thread per core) and reject other values as a usage error naming `--parallel` (exit 2); the batch runs on a rayon pool of N threads scoped to the call, otherwise on the global pool. A pool that cannot be built is a run error whose message names `--parallel` once.

### FR-CLI-032: Exit codes

**Old**: THE SYSTEM SHALL exit 0 when something matched and all inputs were queried, 1 when everything was queried with no match, 2 when an input could not be read, parsed, fetched or queried (or the selector is invalid, or clap rejects usage), and 4 for validation errors from `parse_and_validate`. When a failure and a match coexist the code is 2.

**New**: THE SYSTEM SHALL exit 0 when something matched and all inputs were queried, 1 when everything was queried with no match, 2 when an input could not be read, parsed, fetched or queried (or the selector is invalid, or clap rejects usage, or `--url` is combined with files), and 4 for the other validation errors from `parse_and_validate` (`ArgsError::Invalid`). When a failure and a match coexist the code is 2.

### FR-CLI-048: Selector query in the REPL

**Old**: WHEN a non-command line is entered with a loaded document THE SYSTEM SHALL list at most the first 10 matches as `[i] <name> <text>` with the text truncated to 60 bytes on a char boundary and suffixed `...`, then `... and N more` for the rest; no match prints `No matches found.`; an invalid selector prints `Error: <cause>`; without a document it prints `No HTML loaded. Use :load or :url first.`

**New**: WHEN a non-command line is entered with a loaded document THE SYSTEM SHALL list at most the first 10 matches as `[i] <name> <text>`, one line per match, with whitespace runs collapsed and trimmed and then the text shortened to at most 60 bytes on a char boundary, `...` included, followed by `... and N more` for the rest; no match prints `No matches found.`; an invalid selector prints `Error: <cause>`; without a document it prints `No HTML loaded. Use :load or :url first.`

### FR-CLI-055: Input encoding

**Old**: WHEN `--encoding <LABEL|auto>` is set THE SYSTEM SHALL decode files and stdin as `Soup::parse_bytes` does, write nothing about the encoding to stdout, and log file (`<stdin>`), encoding, source and `had_replacements` as a debug event on stderr. It is a usage error with `--url` and `--interactive`. Without it non-UTF-8 input fails as before.

**New**: WHEN `--encoding <LABEL|auto>` is set THE SYSTEM SHALL decode files and stdin as `Soup::parse_bytes` does, write nothing about the encoding to stdout, and log file (`<stdin>`), encoding, source and `had_replacements` as a debug event on stderr. It is a usage error with `--url`, `--interactive`, `--explain` and `--xml`. Without it non-UTF-8 input fails as before.

### FR-CLI-056: Streaming mode

**Old**: WHEN `--stream` is set with `--attribute` and a positional selector THE SYSTEM SHALL print one attribute value per match, as plain text, while reading, matching tags as written in the source. It SHALL reject `--select`, `--first`, JSON/CSV/HTML output, `--url`, `--encoding`, `--interactive`, `--explain` and missing `--attribute` as usage errors, exit 4 for a selector that `depends_on_tree()` and exit 2 for a selector `lol_html` does not accept; `--threads` has no effect and the 64 MiB streaming memory limit applies.

**New**: WHEN `--stream` is set with `--attribute` and a positional selector THE SYSTEM SHALL print one attribute value per match, as plain text, while reading, reading the input as UTF-8 whatever `meta` declares and matching selector values decoded (FR-STRM-034). It SHALL reject `--select`, `--first`, JSON/CSV/HTML output, `--url`, `--encoding`, `--xml`, `--interactive`, `--explain` and missing `--attribute` as usage errors, exit 4 for a selector that `depends_on_tree()` and exit 2 for a selector the streaming parser does not accept; `--threads` has no effect and the 64 MiB streaming memory limit applies.
