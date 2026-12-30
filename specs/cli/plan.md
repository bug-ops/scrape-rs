---
tags: [sdd, plan, cli]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[tasks]]", "[[../product/SRS]]", "[[../soup-api/spec]]", "[[../query/spec]]"]
---

# CLI implementation plan (scrape-cli)

## Architecture

```mermaid
flowchart TD
    A[main.rs main / run] --> B[args.rs Args::parse_and_validate]
    A --> C{mode}
    C -->|--interactive| R[repl.rs Repl::run]
    C -->|--explain| X[run_explain -> scrape_core::query::explain]
    C -->|extract| E[extract.rs Query + Extractor]
    E -->|no files| S[run_single: read_input stdin or fetch.rs]
    E -->|files| F[run_files -> batch.rs process_files rayon]
    S --> M[Matches: Soup + selected NodeIds]
    F --> M
    M --> O[output Output trait: Text Json Html Csv, renders one match at a time]
    O --> T[terminal.rs Controls]
    T --> P[PipeWriter stdout]
    R --> FE[fetch.rs fetch_url]
    S --> FE
    E --> CORE[scrape-core Soup CompiledSelector]
    R --> CORE
```

The crate is a thin shell over `scrape-core` (feature `full`); it never depends on a binding crate.

## Key design decisions

| Decision | What the code does | Why (as evidenced) | Where |
|----------|--------------------|--------------------|-------|
| Selector compiled before input | `Query::single/named` run before reading stdin or files | an invalid selector fails fast and is reported once, not per file | `main.rs` `run`, `extract.rs` |
| `Capture` selected by format | `Markup` only for JSON/HTML | avoid computing outer HTML for text/CSV | `extract.rs` |
| `Status` enum for exit codes | `Matched`/`NoMatch`/`Failed` mapped to 0/1/2 | partial failure must dominate (#333) | `main.rs` |
| Validation exit code 4 | `parse_and_validate` returns `Err(String)` | distinguish argument errors from runtime errors | `args.rs`, `main.rs` |
| Positional selector re-interpreted | with `--select`, first positional becomes a file | clap cannot know the role of the first positional | `args.rs` |
| `OutputContext` passed to every formatter | one place for file name, delimiter, header state and control handling | one set of rules for all formats (#380) | `output/mod.rs` |
| Lazy `Results` | `Matches` holds the `Soup` and node ids; formatters render per match | nested matches repeat each other, so eager rendering cost input times depth (#474) | `extract.rs` |
| Bounded worker output | a worker formats up to 4 MiB per file; larger output is formatted again while written | work stays on the workers, memory stays bounded | `output/bounded.rs`, `main.rs` `query_file` |
| `Controls`/`Notation` | C0 (except tab, newline), DEL and C1 are escaped only when the stream is a terminal; diagnostics go through `report` | page content must not drive the terminal (#474) | `terminal.rs` |
| Usage errors re-rendered | clap errors are parsed again without styles and escaped | clap strips escape sequences together with its colours | `args.rs` |
| `Output` trait via `&mut dyn Write` | formatters separate single vs named, plus `write_header` | one dispatch (`format`) from `Selection` shape | `output/mod.rs` |
| `PipeWriter` | swallows `BrokenPipe` and drops later writes | `... | head` is not an error | `output/pipe.rs` |
| Batch via rayon | own pool, at most `2 * threads` files in flight, results emitted in file order | speed, ordered results | `batch.rs` |
| Fetch hardening | global timeout, 10 MiB cap, https-only redirects, SOCKS proxy refused, error texts never include URL | prevent token leaks, downgrade and a connection that skips the configured proxy | `fetch.rs` |
| Bytes and header charset leave `fetch.rs`; one function decodes | `fetch_url -> Page`, `Markup::parse_page` for `--url`, `-i --url` and `:url` | `ureq`'s transcoder truncated bodies and decoded `text/*` only (#461-#464); XML has no byte entry in core, hence `encoding_rs` in this crate | `fetch.rs`, `input.rs` |
| Logging via tracing without `log` bridge | `set_global_default`, no `init()` | `ureq` log records can carry the URL | `main.rs` `init_tracing` |
| REPL generic over `BufRead`/`Write` | `Repl::run(input, out)` | testable in-process | `repl.rs` |
| Explicit-stack `:tree` | iterative pre-order with cap | deep documents cannot overflow the stack | `repl.rs` `cmd_tree` |

## Project structure

```
crates/scrape-cli/
  Cargo.toml                 bin "scrape"; feature url (default) -> ureq/rustls
  README.md                  user-facing docs (tech-writer owned)
  src/main.rs                entry, Status, modes, run_single/run_files, init_tracing
  src/args.rs                Args, OutputFormat, ColorMode, validation
  src/extract.rs             Query, Extractor, Extraction, Matches, Capture
  src/batch.rs               process_files, FileResult
  src/fetch.rs               FetchConfig, FetchError, fetch_url (feature url)
  src/repl.rs                Repl, :commands
  src/input.rs               input decoding, Decoding, Extracted
  src/stream.rs              --stream
  src/terminal.rs            Controls, Notation, TerminalWriter, report
  src/output/{mod,text,json,html,csv,pipe,bounded}.rs
  tests/cli_test.rs          end-to-end via assert_cmd
  tests/acceptance_272.rs    --url, --timeout, -o html, :tree, fetch log hygiene
  tests/url_charset_cli.rs   non-ASCII Content-Type
  tests/output_hardening.rs  output order, bytes into pipes, over-budget output
```

## API design

CLI surface (see [[spec]] section 3):

```
scrape [OPTIONS] [SELECTOR] [FILES]...
  -s NAME=SELECTOR   -o text|json|html|csv   -a ATTR   -1   -c auto|always|never
  -p   -0   -q   -j N   -H   --no-filename   -u URL   --timeout S   -i   --explain
```

Exit codes: 0 matched, 1 no match, 2 runtime error (and clap usage errors), 4 validation error.
Rust-level API is crate-private (binary crate), documented with `//!` and `///`.

## Testing strategy

| Layer | Files | Coverage |
|-------|-------|----------|
| Unit | `args.rs`, `extract.rs`, `input.rs`, `batch.rs`, `output/*.rs`, `terminal.rs`, `fetch.rs`, `repl.rs` | parsing helpers, formatters, terminal escaping, fetch error mapping, REPL commands in-process |
| Integration | `tests/cli_test.rs`, `tests/output_hardening.rs`, `tests/url_charset_cli.rs` | flags, exit codes, explain, files/stdin, closed stdout, REPL, output order and bytes, charset headers |
| Acceptance | `tests/acceptance_*.rs`, `tests/accept_*.rs` | per-change acceptance behaviour |

Gaps: `-0` with named text, `--timeout 0`, `--help` EXAMPLES block, `url`-less build in CI, terminal behaviour beyond the unit tests (manual PTY check).

## Performance

- Parallelism only across files (rayon); one document is parsed single-threaded.
- Outer HTML and attribute maps are materialized only for JSON/HTML.
- Output goes through a `BufWriter` around `PipeWriter` over a locked stdout, so large outputs are block buffered (#425).
- Memory: whole file or body is read before parsing; output is rendered one match at a time, with at most 4 MiB held per file by a worker; `--stream` (`stream.rs`) reads in chunks instead.

## Security

- URL hygiene: no URL in errors (`FetchError`, `describe` allow-list), host-only logging, `source` not exposed.
- HTTPS downgrade refusal; response cap 10 MiB; global timeout up to 86400 s.
- HTML comment sanitization for filenames and selector names.
- Inputs are untrusted HTML: default parser limits (depth 512, 1024 attributes per tag, 100000 extra nodes); control characters are escaped on a terminal.
- Cryptography: TLS through `ureq` + `rustls` (`aws-lc-rs`, hybrid `X25519MLKEM768` first); PQC gap in certificate authentication tracked in #310 (see [[spec#NFR-SEC-CLI-005]]).
- No `unsafe` (workspace `deny`).

## Constitution compliance

| Rule | Status |
|------|--------|
| `unsafe_code = deny` | compliant, no unsafe in the crate |
| No `unwrap`/`expect` in non-test code | compliant (`?`, `Context`, `map_or_default`); tests use `unwrap` |
| `missing_docs = warn` | module and public item docs present; binary-internal items documented |
| clippy pedantic + nursery | `#[expect(..., reason)]` used for `struct_excessive_bools`, `unused_variables` (no `url`), `unused_self`/`needless_pass_by_ref_mut` |
| No `#[allow]` | compliant |
| CHANGELOG updated for breaking changes | CLI breaking changes listed under `[0.3.0]` (#321, #333) |
| PQC | hybrid key exchange offered; classical certificates, gap tracked in #310 |

## Risks

| Risk | Impact | Mitigation / status |
|------|--------|---------------------|
| Docs claim non-existent flags/perf | low | tech-writer pass |
| Fetch behaviour depends on `ureq` defaults (redirects, proxy) | low-medium | pin in `FetchConfig` or document |
| Certificate authentication is not post-quantum | policy | #310; upstream ML-DSA Web PKI |
| CI covers only default features of the CLI crate for `url`-less path | low | add `--no-default-features` job |

## Contracts

| Item | Preconditions | Postconditions | Undefined / unspecified |
|------|---------------|----------------|-------------------------|
| `Args::parse_and_validate() -> Result<Args, ArgsError>` | process arguments available | on `Ok`, either `interactive`/`explain`, or a selector or `selects` present; `named` holds every `selects` entry with unique names; CSV implies non-empty `selects`; `url` and `files` not both set; with `selects`, `selector` is `None` | the process exits on clap errors, after an escaped message; validation is skipped in `-i`/`--explain` |
| `args::parse_named` | none | `NamedSelector`s split at the first `=`, in command-line order; a missing `=` or a repeated name is an error | empty name |
| `Args::show_filename` | none | see FR-CLI-009 | none |
| `Query::single/named` | selector strings | compiled selectors or error naming selector (and name) | empty name |
| `Extractor::extract(markup, text)` | decoded text | `Matches` shape equals query shape; order is document order; `first_only` yields at most 1 per selector | exceeding parser limits returns `ParseError`; no partial result |
| `Extractor::has_value(matches)` | matches of the same extractor | true iff some selected element yields a value; renders nothing | none |
| `batch::process_files(files, threads, process, emit)` | `process` is `Sync` | one `FileResult` per started file, emitted in file order; per-file errors captured; an `emit` error stops the run; at most `2 * threads` files in flight | `threads = Some(0)` (one per core) |
| `format_within(limit, format)` | none | the bytes written, or `None` past `limit`; other errors passed on | none |
| `Controls::apply`, `TerminalWriter` | each `write` holds whole UTF-8 characters | controls escaped for terminals, bytes unchanged otherwise | a split character is `InvalidData` |
| `Output::format*` | writer open | writes complete records for the given matches; no trailing newline guarantees for HTML named groups beyond delimiter | colour never applied outside text; `-0` applies to text and HTML records and to HTML comments |
| `PipeWriter::write/flush` | inner writer | after the first `BrokenPipe` all writes return `Ok(len)` and are discarded; other errors pass through | partial writes before the break |
| `fetch_url(url, &FetchConfig)` | none | `Ok(Page)` for 2xx/3xx final response within limits, `body` at most `max_size` bytes, decompressed and undecoded; otherwise `FetchError` variant whose `Display` excludes the URL | redirect count and HTTP(S) proxy use are `ureq` defaults (SOCKS: [[spec]] FR-CLI-053); behaviour for `timeout = 0` |
| `Markup::parse_page(&Page, label)` | feature `url` | a `Soup` decoded by the table of [[spec]] FR-CLI-040, or `PageError` | `charset` when `Content-Type` holds a non-ASCII byte (#466) |
| `Repl::new/with_fetch_config/load/run` | `run` gets a `BufRead` and `Write` | `run` returns after `:quit` or input end, flushing output; `load` keeps the old document on parse error and always returns `Ok` unless writing fails | invalid UTF-8 input is an `io::Error` returned to the caller |
| `main` | none | exit code per [[spec]] FR-CLI-032 | exit codes of signals (SIGPIPE disposition left to Rust runtime default) |

## Change gated-release-cli-records (2026-12-30)

Decisions: record mode is its own run (`records.rs`), not flags read by the other modes; it uses no new `scrape-core` API; `--each` reuses `-s` with an `@ATTR` suffix; records are JSON lines or CSV only. `url` 2.x is an optional dependency of feature `url`. `--exclude` walks text in the CLI, because a core option would need parity in three bindings.

| Item | Preconditions | Postconditions | Undefined behaviour |
|---|---|---|---|
| record-mode invocation | `--each`, at least one uniquely named field, `-o json` or `csv` | one record per match in document order, every field present; exit 0 with records, 1 without, 2 on selector, input or limit errors, 4 on invalid field definitions | none intended |
| `--absolute-urls` | feature `url`, a run that prints an attribute | resolvable URL attributes are absolute, others as written; no user info of the base | resolution of `srcset` and of URLs inside markup (not done) |

No new public library API.
