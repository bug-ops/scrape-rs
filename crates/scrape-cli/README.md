# scrape-cli

[![Crates.io](https://img.shields.io/crates/v/scrape-cli)](https://crates.io/crates/scrape-cli)
[![MSRV](https://img.shields.io/badge/MSRV-1.100-blue)](https://github.com/bug-ops/scrape-rs)
[![License](https://img.shields.io/crates/l/scrape-cli)](../../LICENSE-MIT)

HTML extraction with CSS selectors from the command line. Rust-powered, shell-friendly.

## Installation

```bash
cargo install scrape-cli
```

<details>
<summary>Pre-built binaries</summary>

Download from [GitHub Releases](https://github.com/bug-ops/scrape-rs/releases):

```bash
# macOS (Apple Silicon)
curl -L https://github.com/bug-ops/scrape-rs/releases/latest/download/scrape-darwin-aarch64.tar.gz | tar xz

# macOS (Intel)
curl -L https://github.com/bug-ops/scrape-rs/releases/latest/download/scrape-darwin-x86_64.tar.gz | tar xz

# Linux (x86_64)
curl -L https://github.com/bug-ops/scrape-rs/releases/latest/download/scrape-linux-x86_64.tar.gz | tar xz

# Linux (ARM64)
curl -L https://github.com/bug-ops/scrape-rs/releases/latest/download/scrape-linux-aarch64.tar.gz | tar xz
```

For Windows (x86_64), download `scrape-windows-x86_64.zip` from the release page.

</details>

> [!IMPORTANT]
> Requires Rust 1.100 or later when building from source.

## Quick start

```bash
# Extract h1 text from file
scrape 'h1' page.html

# Extract from stdin
curl -s example.com | scrape 'title'

# Extract links as JSON
scrape -o json 'a[href]' page.html
```

## Usage

<details open>
<summary><strong>Basic extraction</strong></summary>

```bash
# Extract text content
scrape 'h1' page.html
# Output: Welcome to Our Site

# Extract attribute value
scrape -a href 'a.nav-link' page.html
# Output: /home
#         /about
#         /contact
# Elements without the attribute are skipped (`null` in JSON, an empty CSV cell)

# First match only
scrape -1 'p' page.html
# Output: First paragraph text
```

</details>

<details>
<summary><strong>Output formats</strong></summary>

```bash
# Plain text (default)
scrape 'h1' page.html
# Output: Hello World

# JSON: one object per match
scrape -o json 'a[href]' page.html
# Output: [{"attrs":{"href":"/a"},"html":"<a href=\"/a\">Link 1</a>","text":"Link 1"}]

# Pretty JSON
scrape -o json -p 'a' page.html

# HTML fragments
scrape -o html 'div.content' page.html

# CSV (requires named selectors)
scrape -o csv -s name='td:nth-child(1)' -s price='td:nth-child(2)' table.html
# Output: name,price
#         "Product A","$10.00"
```

</details>

<details>
<summary><strong>Named selectors</strong></summary>

```bash
# Extract multiple fields
scrape -o json \
  -s title='h1' \
  -s links='a[href]' \
  -s images='img[src]' \
  page.html
# Output: {"title":[{"attrs":{},"html":"<h1>Page Title</h1>","text":"Page Title"}],"links":[...],"images":[...]}
```

Every match is an object with `text`, `attrs`, and `html` (the outer HTML). This is the same for a single
selector, named selectors, stdin, and batch mode. With `-a`, `text` holds the attribute value, or `null`
for an element without it. Names must be unique, and every format lists them in the order given.

With `--select`, every positional argument is an input file:

```bash
scrape --select title='h1' page.html
```

</details>

<details>
<summary><strong>Records, limits, and trimming the output</strong></summary>

```bash
printf '%s' '<ul><li><a href="/widget">Widget</a> <span class="price">$19.99</span></li><li><a href="/gadget">Gadget</a></li></ul>' > page.html

# One record per <li>: a missing field stays empty instead of shifting later rows up
scrape --each li -o csv -s name=a -s price=.price -s url=a@href page.html
# Output: name,price,url
#         Widget,$19.99,/widget
#         Gadget,,/gadget

# At most one match per selector, or one record with --each
scrape --limit 1 -a href a page.html
# Output: /widget

# Keep only some JSON keys
scrape -o json --json-keys text a page.html
# Output: [{"text":"Widget"},{"text":"Gadget"}]

# Leave the text of matching descendants out
scrape -1 --strip --exclude .price li page.html
# Output: Widget

# Resolve links against a base address
scrape --absolute-urls --base-url https://shop.example/ -a href a page.html
# Output: https://shop.example/widget
#         https://shop.example/gadget
```

With `--each`, `NAME=SELECTOR` is the text of the first match inside the record and `NAME=SELECTOR@ATTR` an
attribute of it; `:scope` is the record itself. It needs `-s` and `-o json` (one object per line) or `-o csv`.

With `--absolute-urls`, the base is the `<base href>` of the document, else the address a `--url` page was fetched
from or the one given with `--base-url`. Without a base, relative values stay as written. A base longer than 8 KiB
is not used: an overlong `<base href>` gives way to the address, and an overlong address leaves the values as written.
A resolved link can repeat the query of the fetched address, tokens included.

Spreadsheet programs evaluate CSV cells that start with `=`, `+`, `-` or `@` as formulas. `--escape-formulas`
puts `'` before every cell, header and file name that starts with one of these, their full-width forms, a tab or a
line break, and before such a sign or a tab that follows a `;` or a line break inside a cell. Negative numbers are
escaped too. Import the file as comma separated: splitting at a tab or `|` is not covered.

</details>

<details>
<summary><strong>Text separators, encodings, and streaming</strong></summary>

```bash
# Put a separator between the pieces of text, and trim each piece
printf '<ul><li> <b>a</b> <i>b</i> </li></ul>' | scrape --separator ' | ' --strip li
# Output: a | b

# Input that is not UTF-8: detect it, or name the encoding
printf '<p>caf\351</p>' | scrape --encoding auto p
# Output: café

# Print an attribute of each tag while the input is read, without building a document
scrape --stream -a href 'a' huge.html
```

`--stream` matches tags as written in the source, so it accepts only selectors a single tag can answer (no combinators
or positional pseudo-classes), needs `-a`, and prints plain text.

Selectors support `:has()`, `:is()`, `:where()`, form states such as `:checked`, `:lang()`, and
`:-scrape-contains("text")`.

</details>

<details>
<summary><strong>XML input</strong></summary>

```bash
# Feeds and sitemaps: names keep their case, selectors match them ignoring it
scrape --xml loc sitemap.xml

# A prefix is part of the name and is escaped
scrape --xml 'item > media\:title' feed.rss
```

XML files and standard input have to be UTF-8; a `--url` page is decoded by its byte order mark or `Content-Type` charset, else as UTF-8. `--xml` cannot be combined with `--stream`, `--explain` or `--encoding`.

</details>

<details>
<summary><strong>Batch processing</strong></summary>

```bash
# Process multiple files (parallel by default)
scrape 'h1' pages/*.html
# Output: pages/page1.html: Welcome
#         pages/page2.html: About Us
#         pages/page3.html: Contact

# Control parallelism, at most 1024 threads; 0 means one per core
scrape -j 4 'h1' pages/*.html
```

With `-o json`, batch mode prints one `{"file": ..., "results": ...}` document per file, one per line.
With `-o csv`, all files make one table whose first column is `file`.

> [!TIP]
> Batch processing uses all CPU cores by default. Use `-j N` to limit threads.

</details>

<details>
<summary><strong>Pipeline integration</strong></summary>

```bash
# NUL delimiter for xargs
scrape -0 -a href 'a' page.html | xargs -0 -I{} curl {}

# Suppress errors
scrape -q 'h1' *.html 2>/dev/null

# Errors as one JSON object per line on stderr
scrape --error-format json 'a::text' page.html

# Disable filename prefix
scrape --no-filename 'h1' *.html
```

A JSON error has `kind` (`usage`, `selector`, `input`, `fetch`, `limit` or `output`) and `message`, plus `file`,
`column` and `hint` when known. A hint says what to write instead of `::text`, `::attr()`, `:contains()` or XPath;
text errors show it on a `Hint:` line.

In labelled text lines (`name: value` or `file: value`), line breaks are printed escaped, such as `\n`, so a value
cannot start a line of its own. Use JSON to read exact values.

</details>

<details>
<summary><strong>Fetch from URL</strong></summary>

```bash
# Fetch and extract directly from a URL
scrape -u https://example.com 'title'

# Set a custom request timeout (seconds)
scrape -u https://example.com --timeout 10 'h1'

# Override a wrong charset
scrape -u https://example.com --encoding windows-1251 'h1'
```

A fetched page is decoded as a browser would: by a byte order mark, else the `Content-Type` charset, else a
`meta` declaration, else as UTF-8 or windows-1252. `--encoding LABEL` overrides the header and `meta`. A header
charset that cannot be honored, or XML with bytes that are invalid in its encoding, fails with exit code 2; in
HTML such bytes become U+FFFD without an error.

`--url` replaces file input, so it cannot be combined with `FILES`. The fetch fails with exit code 2 on an
HTTP status of 400 or above, when `--timeout` expires, or when the body exceeds 10 MiB.

An `https` URL stays on `https`: a redirect to an `http` address is refused, and the fetch fails with exit
code 2. `--timeout` accepts at most 86400 seconds (24 hours) and rejects larger values.

HTTP and HTTPS proxies from the environment are used; SOCKS proxies are not supported, and a fetch that would need one, or that meets an unparsable proxy value, fails.

</details>

<details>
<summary><strong>Explain a selector</strong></summary>

```bash
scrape --explain 'div.content > p:nth-child(2)'
# Output: Selector: div.content > p:nth-child(2)
#         Specificity: (0, 1, 2)
#         Description: Elements matching a child selector
#
#         Optimization hints:
#           - Consider caching this compiled selector for reuse
```

> [!TIP]
> Use `--explain` to debug selector specificity and get optimization hints before running it against real data.

</details>

<details>
<summary><strong>Interactive REPL</strong></summary>

```bash
scrape -i
# scrape-rs interactive mode
# Commands: :load <file>, :url <url>, :explain <selector>, :history, :help, :quit

# Start with a document loaded
scrape -i page.html
scrape -i -u https://example.com
```

After loading a document, type a selector to query it, or `:tree` to print its elements as an indented
`name#id.class` outline (the first 100 elements). In a terminal the line can be edited and Up recalls earlier
input; nothing is written to disk.

</details>

<details>
<summary><strong>Diagnostics</strong></summary>

The CLI logs nothing unless `RUST_LOG` is set. Logs go to stderr, so they do not mix with results:

```bash
RUST_LOG=debug scrape -u https://example.com 'title'
```

A URL fetch logs the host only, never the full URL.

</details>

## Options

| Option | Short | Description |
|--------|-------|-------------|
| `--output FORMAT` | `-o` | Output format: text, json, html, csv |
| `--select NAME=SEL` | `-s` | Named selector extraction |
| `--attribute ATTR` | `-a` | Extract attribute instead of text |
| `--each SELECTOR` | | One record per match, with the `-s` fields read inside it |
| `--limit N` | | At most `N` matches per selector and input, or records |
| `--json-keys LIST` | | Keep only some of `attrs`, `html`, `text` in JSON |
| `--exclude SELECTOR` | | Leave the text of matching descendants out |
| `--absolute-urls` | | Print URL attributes as absolute URLs |
| `--base-url URL` | | Base for relative URLs of files and stdin |
| `--error-format FORMAT` | | Error format on stderr: text (default) or json |
| `--escape-formulas` | | Keep CSV cells from being read as spreadsheet formulas |
| `--separator S` | | Put `S` between the pieces of text of a match |
| `--strip` | | Trim each piece of text and drop empty ones |
| `--encoding LABEL\|auto` | | Decode files and stdin like a browser; override the charset of a `--url` page |
| `--stream` | | Print attribute values while reading (needs `-a`) |
| `--xml` | | Read the inputs as XML |
| `--first` | `-1` | Return only first match |
| `--pretty` | `-p` | Pretty-print JSON output |
| `--null` | `-0` | NUL delimiter for text and HTML (for xargs) |
| `--color MODE` | `-c` | Colorize: auto, always, never |
| `--parallel N` | `-j` | Parallel threads for batch |
| `--quiet` | `-q` | Suppress error messages |
| `--with-filename` | `-H` | Always show the file name |
| `--no-filename` | | Never show the file name |
| `--url URL` | `-u` | Fetch HTML from a URL instead of a file |
| `--timeout SECONDS` | | Request timeout for URL fetch (default: 30, maximum: 86400) |
| `--interactive` | `-i` | Start interactive REPL mode |
| `--explain` | | Explain selector specificity and optimization hints |

> [!NOTE]
> `--url`, `--timeout`, `--absolute-urls` and `--base-url` require the `url` feature, which is enabled by default.
> Some options cannot be combined; see the
> [options reference](https://bug-ops.github.io/scrape-rs/reference/cli-options.html).

## Exit codes

| Code | Meaning |
|------|---------|
| 0 | Success, matches found |
| 1 | No matches found, or no matched element has the `-a` attribute |
| 2 | Runtime error: an invalid selector, one `--stream` does not support, an input that cannot be read, fetched or decoded, or a document over a parse limit: nested deeper than 512 elements, more than 1024 attributes on a tag, or more than 100000 extra nodes. Also conflicting options |
| 4 | Argument validation error, such as `--each` without `-s`, a repeated `--select` name or a tree-dependent selector with `--stream` |

With several files, one that cannot be read or passes a parse limit makes the exit code 2, even if other files
matched. The matches from those other files are still printed.

On a terminal, control characters and Unicode bidirectional controls from page content, file names and errors are
shown escaped. Pipes and files receive them unchanged, except for the line breaks of labelled text lines.

A closed stdout, as in `scrape 'a' page.html | head`, is not an error: it does not change the exit code.

## Documentation

- [Command-line guide](https://bug-ops.github.io/scrape-rs/advanced/cli.html)
- [CLI options and exit codes](https://bug-ops.github.io/scrape-rs/reference/cli-options.html)
- [Upgrading from 0.3 to 0.4](https://bug-ops.github.io/scrape-rs/migration/upgrading-to-0.4.html)

## Built on Servo and Cloudflare

**Parsing & Selection (Servo browser engine):**
- [html5ever](https://crates.io/crates/html5ever) — Spec-compliant HTML5 parser
- [selectors](https://crates.io/crates/selectors) — CSS selector matching engine

**Streaming Parser (Cloudflare):**
- [lol_html](https://github.com/cloudflare/lol_html) — High-performance streaming HTML parser with an event-driven API

## Related packages

| Platform | Package |
|----------|---------|
| Rust | [`scrape-core`](https://crates.io/crates/scrape-core) |
| Python | [`fast-scrape`](https://pypi.org/project/fast-scrape) |
| Node.js | [`@fast-scrape/node`](https://www.npmjs.com/package/@fast-scrape/node) |
| WASM | [`@fast-scrape/wasm`](https://www.npmjs.com/package/@fast-scrape/wasm) |

## License

MIT OR Apache-2.0
