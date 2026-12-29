# CLI Options and Exit Codes

The complete reference for the `scrape` command. For a guided introduction see [Command-Line Tool](../advanced/cli.md).

## Synopsis

```text
scrape [OPTIONS] [SELECTOR] [FILES]...
```

- `SELECTOR`: a CSS selector. Omit it only when you pass `--select`.
- `FILES`: input HTML files. With no files, `scrape` reads standard input. With `--select`, every positional argument is a file.

## Options

| Option | Short | Argument | Description |
|--------|-------|----------|-------------|
| `--select` | `-s` | `NAME=SELECTOR` | Named extraction. Repeatable, with unique names. Replaces the positional selector |
| `--output` | `-o` | `text`, `json`, `html`, `csv` | Output format. Default `text`. `csv` requires `--select` |
| `--attribute` | `-a` | `ATTR` | Extract an attribute value instead of text. Elements without the attribute have no value |
| `--separator` | | `S` | Put `S` between the pieces of text of a match. Not with `-a`, `-o html`, `-i`, `--explain` |
| `--strip` | | | Trim each piece of text and leave out empty ones. Same restrictions as `--separator` |
| `--encoding` | | `LABEL` or `auto` | Decode files and stdin like a browser instead of requiring UTF-8. Not with `--url`, `-i`, `--explain` or `--xml` |
| `--stream` | | | Print an attribute of each matching tag while reading, without a document. Needs `-a` and a positional selector without combinators or tree-dependent pseudo-classes. Not with `-s`, `-1`, `-o json\|csv\|html`, `--url`, `--encoding`, `-i`, `--explain`, `--xml` |
| `--xml` | | | Read the inputs as XML. Files and standard input have to be UTF-8. Not with `--encoding`, `--stream` or `--explain` |
| `--first` | `-1` | | Return only the first match |
| `--pretty` | `-p` | | Indent JSON output |
| `--null` | `-0` | | End each text or HTML result with a NUL byte instead of a newline |
| `--color` | `-c` | `auto`, `always`, `never` | Color text output (file names and selector names). Default `auto` |
| `--quiet` | `-q` | | Suppress error messages |
| `--parallel` | `-j` | `N` | Number of threads for several files, at most 1024. Default, and `0`: one per core |
| `--with-filename` | `-H` | | Show the file name, also for a single file |
| `--no-filename` | | | Never show the file name. Cannot be combined with `-H` |
| `--url` | `-u` | `URL` | Fetch HTML from a URL instead of reading files. Cannot be combined with `FILES` |
| `--timeout` | | `SECONDS` | Fetch timeout. Default 30, at most 86400 |
| `--interactive` | `-i` | | Start the interactive prompt, with the file or `--url` document loaded. Cannot be combined with `-s`, `-o`, `-a`, `-1`, `-p`, `-0`, `-j`, `-H`, `--no-filename` or `--explain` |
| `--explain` | | | Explain the selector (specificity, hints) and exit |
| `--help` | `-h` | | Print help |
| `--version` | `-V` | | Print the version |

`--url` and `--timeout` need the `url` feature, which is on by default.

## Output formats

### `text`

One value per line. With several files, each line is prefixed with `file: `. With `--select`, lines look like `name: value`, grouped by name in the order of the `--select` options.

### `json`

Each match is an object:

```json
{"text": "$19.99", "attrs": {"class": "price"}, "html": "<span class=\"price\">$19.99</span>"}
```

| Invocation | Shape |
|------------|-------|
| One selector | An array of match objects |
| `--select` | An object mapping each name to an array of match objects |
| Several files | One document per input file, one per line: `{"file": "a.html", "results": ...}` |

Every input that can be read yields a document, `[]` when nothing matches. `results` is the array or object described above. `-H` adds the wrapper for a single file and `--no-filename` removes it.

With `-a ATTR`, `text` holds the attribute value, or `null` for an element without the attribute. Named results, `attrs` and `html` keep the requested and source order.

### `html`

The outer HTML of each match, one per line. With `-a ATTR`, elements without the attribute are left out.

### `csv`

Requires `--select`. The first row holds the names in the order given; row *n* holds the *n*th match of every selector, with an empty cell where a selector has fewer matches or the element lacks the `-a` attribute.

Several files make one table with one header, written as the files finish, in input order. When the file name is shown it is the first column, `file`, and no selector may have that name.

## Exit codes

| Code | Meaning |
|------|---------|
| `0` | Success, at least one match |
| `1` | No matches, or no matched element has the `-a` attribute |
| `2` | Runtime error: invalid selector, a selector `--stream` does not support, unreadable or invalid input file, failed fetch, document nested deeper than 512 elements, conflicting options |
| `4` | Argument validation error: no selector, a tree-dependent selector with `--stream`, CSV without `--select`, a `--select` value without `=` or with a repeated name, a selector named `file` next to the CSV file column, or `-i` with more than one file |

With several files, a file that cannot be read or parsed makes the exit code `2` even if the others matched; their results are still printed. A closed output pipe (`scrape ... | head`) does not change the exit code.

## Fetching URLs

- The fetch fails with exit code `2` on an HTTP status of 400 or above, on timeout, or when the response body exceeds 10 MiB.
- An `https` URL stays on `https`: a redirect to `http` is refused.
- HTTP and HTTPS proxies from the environment are used. SOCKS proxies are not supported: with a SOCKS or unparsable proxy value the fetch fails unless `NO_PROXY` excludes the host, and then its redirects are refused.
- `--url` and `:url` decode a `text/*` response, including `text/xml`, using a supported `charset` from the HTTP `Content-Type` header. If the charset is missing or unknown, they read the body as UTF-8 and replace invalid bytes.
- Other content types, such as `application/xhtml+xml` and `application/xml`, ignore that `charset`: the fetch fails with exit code `2` if the body is not UTF-8.
- A `<meta charset>` tag or an XML declaration alone does not change the decoding. The 10 MiB limit applies to the body after conversion to UTF-8.

## XML

With `--xml`, files, standard input, `--url` and `-i` documents are read as XML. Names keep their case and selectors match them ignoring ASCII case. A prefix is part of the name and is escaped in a selector:

```bash
scrape --xml 'item > media\:title' feed.xml
scrape --xml -a url 'enclosure' feed.xml
```

Malformed input is read as far as it can be; `-o html` writes XML, which must not be inserted into an HTML page.

## Input encoding

Files and standard input must be valid UTF-8 unless `--encoding` is given; see [Other encodings](../advanced/cli.md#other-encodings).

## Interactive commands

| Command | Action |
|---------|--------|
| `:load <file>` | Parse a file |
| `:url <url>` | Fetch and parse a URL |
| `:count <selector>` | Print the number of matches |
| `:tree` | Print the first 100 elements as an indented outline |
| `:explain <selector>` | Explain a selector |
| `:history` | List earlier input |
| `:help`, `:h` | Show help |
| `:quit`, `:q` | Exit |

Any other input is run as a selector against the loaded document. The first 10 matches are listed, one line each, with runs of whitespace in the text shown as one space.

When standard input and output are a terminal, the line can be edited and Up and Down recall the earlier lines of the session. Ctrl-C drops the line and Ctrl-D exits. Nothing is written to disk.

## Environment

| Variable | Effect |
|----------|--------|
| `RUST_LOG` | Enables logging to standard error, for example `RUST_LOG=debug`. `RUST_LOG=scrape=debug` also reports the encoding of each input with `--encoding` |
