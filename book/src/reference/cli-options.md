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
| `--each` | | `SELECTOR` | One record per match, with the `--select` fields read inside it. Needs `-s` and `-o json\|csv`. Not with `-a`, `--stream`, `-i`, `--explain`, `--json-keys` |
| `--limit` | | `N` | At most `N` matches per selector and input, or records with `--each`. At least 1. Not with `-1`, `--stream`, `-i`, `--explain` |
| `--json-keys` | | `LIST` | Comma separated subset of `attrs`, `html`, `text`. Needs `-o json`. Not with `--each`, `-i`, `--explain` |
| `--exclude` | | `SELECTOR` | Leave the text of matching descendants out. Not with `-a`, `-o html`, `--stream`, `-i`, `--explain` |
| `--absolute-urls` | | | Print URL attributes as absolute URLs. Needs an attribute to print. Not with `-o html`, `--stream`, `-i`, `--explain` |
| `--base-url` | | `URL` | Base for relative URLs of files and stdin. Needs `--absolute-urls`. Not with `--url` |
| `--error-format` | | `text`, `json` | How errors are printed on standard error. Default `text` |
| `--escape-formulas` | | | Prefix `'` to CSV cells that start like a spreadsheet formula. Needs `-o csv` |
| `--output` | `-o` | `text`, `json`, `html`, `csv` | Output format. Default `text`. `csv` requires `--select` |
| `--attribute` | `-a` | `ATTR` | Extract an attribute value instead of text. Elements without the attribute have no value |
| `--separator` | | `S` | Put `S` between the pieces of text of a match. Not with `-a`, `-o html`, `-i`, `--explain` |
| `--strip` | | | Trim each piece of text and leave out empty ones. Same restrictions as `--separator` |
| `--encoding` | | `LABEL` or `auto` | Decode files and stdin like a browser instead of requiring UTF-8. A `--url` page is decoded this way anyway, and a label overrides its charset. Not with `-i`, `--stream`, `--explain` or `--xml` |
| `--stream` | | | Print an attribute of each matching tag while reading, without a document. Needs `-a` and a positional selector without combinators or tree-dependent pseudo-classes. Not with `-s`, `-1`, `-o json\|csv\|html`, `--url`, `--encoding`, `-i`, `--explain`, `--xml` |
| `--xml` | | | Read the inputs as XML. Files and standard input have to be UTF-8; see [Fetching URLs](#fetching-urls) for `--url`. Not with `--encoding`, `--stream` or `--explain` |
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

`--url`, `--timeout`, `--absolute-urls` and `--base-url` need the `url` feature, which is on by default.

## Output formats

### `text`

One value per line. With several files, each line is prefixed with `file: `. With `--select`, lines look like `name: value`, grouped by name in the order of the `--select` options. In such labelled lines, line breaks inside a label or value are printed escaped (`\n`, `\r`, `\x0b`, `\x0c`, `\x1c` to `\x1e`, `\x85`, `\u{2028}`, `\u{2029}`); backslashes are not, so read exact values from JSON. Unlabelled lines and `-0` output are not changed.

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

With `-a ATTR`, `text` holds the attribute value, or `null` for an element without the attribute. Named results, `attrs` and `html` keep the requested and source order. `--json-keys` leaves keys out; the order of the others is fixed.

With `--each`, every record is one line: an object with the field names as keys, in the order of the `--select` options, and `null` for a missing value. When the file name is shown, the line is `{"file": "a.html", "record": {...}}`. A run without records prints nothing.

### `html`

The outer HTML of each match, one per line. With `-a ATTR`, elements without the attribute are left out.

### `csv`

Requires `--select`. The first row holds the names in the order given; row *n* holds the *n*th match of every selector, with an empty cell where a selector has fewer matches or the element lacks the `-a` attribute.

Several files make one table with one header, written as the files finish, in input order. When the file name is shown it is the first column, `file`, and no selector may have that name.

With `--each`, each row is one record and an empty cell is a missing value.

Spreadsheet programs evaluate a cell that starts with `=`, `+`, `-` or `@` as a formula. Use `--escape-formulas` when a table of page content is opened in one, and import the file as comma separated; [what it covers](../advanced/cli.md#formulas-in-csv) is in the guide.

## Control characters

On a terminal, control characters other than tab and newline, and the bidirectional controls U+202A to U+202E and U+2066 to U+2069, are shown escaped, on standard output and standard error alike: `\x1b` and `\u{202e}` in text, `\u001b` and `\u202e` in JSON. Pipes and files receive them unchanged, except for the line breaks of [labelled text lines](#text).

## Exit codes

| Code | Meaning |
|------|---------|
| `0` | Success, at least one match |
| `1` | No matches, or no matched element has the `-a` attribute |
| `2` | Runtime error: invalid selector, a selector `--stream` does not support, unreadable or invalid input file, failed fetch, a fetched page that cannot be decoded, document over a parse limit (nested deeper than 512 elements, more than 1024 attributes on a tag, or more than 100000 extra nodes; no option raises them), conflicting options |
| `4` | Argument validation error: no selector, `--each` without `--select`, a tree-dependent selector with `--stream`, CSV without `--select`, a `--select` value without `=` or with a repeated name, a selector named `file` next to the CSV file column, or `-i` with more than one file |

With several files, a file that cannot be read or parsed makes the exit code `2` even if the others matched; their results are still printed. A closed output pipe (`scrape ... | head`) does not change the exit code.

## Errors

With `--error-format json`, each error is one line on standard error: `{"kind": ..., "message": ..., "file": ..., "column": ..., "hint": ...}`. `kind` is `usage`, `selector`, `input`, `fetch`, `limit` or `output`; `file`, `column` and `hint` are present when known. Command-line errors use the same form. No message holds the URL.

## Fetching URLs

- The fetch fails with exit code `2` on an HTTP status of 400 or above, on timeout, or when the response body exceeds 10 MiB.
- An `https` URL stays on `https`: a redirect to `http` is refused.
- HTTP and HTTPS proxies from the environment are used. SOCKS proxies are not supported: with a SOCKS or unparsable proxy value the fetch fails unless `NO_PROXY` excludes the host, and then its redirects are refused.
- The 10 MiB limit applies to the body after decompression and before charset decoding.

### Decoding a fetched page

`--url` and `:url` need no option to decode a page, whatever its content type. The first rule that applies decides:

| Order | HTML | XML (`--xml`) |
|-------|------|---------------|
| 1 | A byte order mark | A byte order mark |
| 2 | A known `--encoding` label | |
| 3 | The `charset` of the `Content-Type` header | The `charset` of the `Content-Type` header |
| 4 | A `<meta charset>` declaration | |
| 5 | UTF-8, if the body is valid UTF-8 | UTF-8 |
| 6 | windows-1252, if the header names no charset | |

Bytes that are invalid in the chosen encoding become U+FFFD in HTML. The XML declaration is not read. An empty `charset` counts as none, an unknown `--encoding` label is ignored, and `--encoding auto` is the same as no option.

The page fails with exit code `2` in these cases:

- The header names a charset that the Encoding Standard maps to its `replacement` encoding, such as `iso-2022-kr` or `hz-gb-2312`, and neither a byte order mark nor `--encoding` decides.
- The header names a charset that the Standard does not know, the body is not valid UTF-8, and nothing earlier in the table applies.
- XML that is not valid in its encoding.

Only the header is checked for a `replacement` charset. Such a label in `<meta charset>` or in `--encoding`, for example `iso-2022-kr`, is not an error: the whole page becomes a single U+FFFD, so a selector for its content matches nothing (exit code `1`), without a message.

A charset that the Standard does not know is ignored without a message when the body is valid UTF-8. That is right for `utf8mb4` and wrong for a 7-bit encoding such as `utf-7`, whose text comes out undecoded.

## XML

With `--xml`, files, standard input, `--url` and `-i` documents are read as XML. Names keep their case and selectors match them ignoring ASCII case. A prefix is part of the name and is escaped in a selector:

```bash
scrape --xml 'item > media\:title' feed.xml
scrape --xml -a url 'enclosure' feed.xml
```

Malformed input is read as far as it can be; `-o html` writes XML, which must not be inserted into an HTML page.

## Input encoding

Files and standard input must be valid UTF-8 unless `--encoding` is given; see [Other encodings](../advanced/cli.md#other-encodings). Fetched pages follow [their own rules](#decoding-a-fetched-page).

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
| `RUST_LOG` | Enables logging to standard error, for example `RUST_LOG=debug`. `RUST_LOG=scrape=debug` also reports the encoding of each input with `--encoding` and of each fetched HTML page |
