# Command-Line Tool

The `scrape` command runs a CSS selector against HTML and prints the result, so shell scripts and one-off investigations need no code. This chapter starts with the one-liner and builds up to multi-file extraction, JSON for other tools, fetching URLs, and the interactive explorer.

## Prerequisites

- `scrape` [installed](../getting-started/installation.md#command-line-tool).

## The sample file

Every example on this page uses `page.html`:

```html
<!DOCTYPE html>
<html><head><title>Shop</title></head><body>
<h1>Welcome to the Shop</h1>
<ul class="products">
  <li class="product"><a href="/widget">Widget</a> <span class="price">$19.99</span></li>
  <li class="product"><a href="/gadget">Gadget</a> <span class="price">$24.50</span></li>
</ul>
<a class="nav" href="/about">About</a>
</body></html>
```

## Step 1: one selector, text out

```bash
scrape h1 page.html
# Welcome to the Shop

scrape '.price' page.html
# $19.99
# $24.50
```

The first argument is the selector; every following argument is a file. Quote selectors so the shell leaves `>`, `[`, and `*` alone. With no file, `scrape` reads standard input, so it fits in a pipeline:

```bash
curl -s https://example.com | scrape title
```

By default the output is the **text** of each match, one per line.

A page can contain control characters that would drive your terminal. When standard output or standard error is a terminal, `scrape` shows them escaped (`\x1b`, or `\u001b` inside JSON), carriage returns included; tabs and newlines are kept. Pipes and files receive the bytes unchanged.

## Step 2: attributes and the first match

```bash
scrape -a href a page.html
# /widget
# /gadget
# /about

scrape -1 '.price' page.html     # -1 / --first: stop after the first match
# $19.99
```

An element without the attribute has no value: text and HTML output skip it, JSON reports `null`, and CSV leaves the cell empty. If no matched element has the attribute, the exit code is `1`.

## Step 3: choose an output format

`-o` selects the format:

| Format | Output |
|--------|--------|
| `text` (default) | One value per line |
| `json` | Machine-readable objects |
| `html` | The matched elements as HTML, one per line |
| `csv` | Table with one column per named selector |

```bash
scrape -o json -1 '.price' page.html
# [{"attrs":{"class":"price"},"html":"<span class=\"price\">$19.99</span>","text":"$19.99"}]

scrape -o json -p -1 '.price' page.html     # -p / --pretty: indented
```

Every JSON match is an object with three keys:

| Key | Value |
|-----|-------|
| `text` | Text content (or the attribute value when you pass `-a`) |
| `attrs` | The element's attributes |
| `html` | The element's outer HTML |

Attributes keep their source order, and whitespace-only text is dropped, just as in the library (`Widget</a><span` has lost its space).

### Separate the pieces of text

When a match contains several elements, their text runs together. `--separator` puts a string between the pieces, and `--strip` trims each piece and leaves out the empty ones:

```bash
scrape -1 'li.product' page.html
# Widget$19.99

scrape -1 --separator ' | ' --strip 'li.product' page.html
# Widget | $19.99
```

Both apply to text, JSON, and CSV output. They cannot be combined with `-a`, `-o html`, `-i`, or `--explain`.

## Step 4: extract several fields at once

Name each selector with `-s NAME=SELECTOR` (repeatable). With `-s`, every positional argument is an input file:

```bash
scrape -s name='li.product a' -s price='.price' page.html
# name: Widget
# name: Gadget
# price: $19.99
# price: $24.50

scrape -o csv -s name='li.product a' -s price='.price' page.html
# name,price
# Widget,$19.99
# Gadget,$24.50

scrape -o json -s name='li.product a' -s price='.price' page.html
# {"name":[{...}],"price":[{...}]}
```

Named output follows the order of the `-s` options, and each name must be unique. CSV pairs the *n*th match of each selector into row *n* and leaves a cell empty when a selector has fewer matches. That works when every record has every field; when a field can be missing, the later values shift up a row, so extract as JSON and join the fields in your own code.

## Step 5: many files at once

Pass several files and `scrape` parses them in parallel, one document per task:

```bash
scrape h1 page.html page2.html
# page.html: Welcome to the Shop
# page2.html: Welcome to the Shop
```

| Option | Effect |
|--------|--------|
| `-H`, `--with-filename` | Always show the file name |
| `--no-filename` | Never show the file name |
| `-j N`, `--parallel N` | Use `N` threads, at most 1024 (default, and `0`: one per core) |

With `-o json`, every file prints one JSON document per line, in input order, also when nothing matches:

```bash
scrape -o json h1 page.html page2.html
# {"file":"page.html","results":[{"attrs":{},"html":"<h1>...</h1>","text":"Welcome to the Shop"}]}
# {"file":"page2.html","results":[{"attrs":{},"html":"<h1>...</h1>","text":"Welcome to the Shop"}]}
```

With `-o csv`, all files make one table with a single header, and the file name is its first column.

An unreadable file does not stop the others: its error is printed to standard error, the remaining files are processed, and the exit code is `2`.

A result is printed as soon as its file and all files before it are done, so output starts before the last file is read.

## Other encodings

Without an option, files and standard input must be UTF-8. `--encoding` decodes them the way a browser would:

```bash
printf '<p>caf\351</p>' | scrape --encoding auto p
# café

scrape --encoding windows-1251 h1 russian.html
```

With `auto`, a byte order mark or a `meta` declaration decides; otherwise the input is read as UTF-8 if valid and as windows-1252 if not. A label wins over `meta` and loses to a byte order mark, and an unknown label is ignored. Standard output never mentions the encoding; to see it, set `RUST_LOG=scrape=debug` and read standard error.

A page fetched with `--url` is decoded this way [without the option](#step-6-fetch-from-a-url). `--encoding` cannot be combined with `-i`, `--stream`, `--explain` or `--xml`.

## XML input

`--xml` reads the inputs as XML, for feeds and sitemaps. Files and standard input have to be UTF-8. A page fetched with `--url` is decoded by its byte order mark or the `charset` in its `Content-Type` header, else as UTF-8; its XML declaration is not read.

```bash
curl -s https://example.com/sitemap.xml | scrape --xml loc
scrape --xml 'item > title' feed.rss
```

Names keep their case, and selectors match them ignoring ASCII case. A prefix is part of the name and is escaped: `media\:title`. `--xml` also works with `--url` and `-i`, and cannot be combined with `--stream`, `--explain` or `--encoding`.

## Stream attribute values

`--stream` prints an attribute of each matching tag **while the input is read**, without building a document. Use it for very large or endless input:

```bash
scrape --stream -a href a page.html
# /widget
# /gadget
# /about
```

It matches tags **as written in the source**, not the parsed document, so only selectors that a single start tag can answer are accepted: type, class, ID, attribute, and `:not()` of those.

| You pass | Result |
|----------|--------|
| A combinator (`ul a`) or a pseudo-class that depends on the tree (`:first-child`, `:has()`) | Rejected, exit code `4` |
| A selector the streaming parser does not support (`a:checked`, `:is(a, area)`) | Rejected, exit code `2` |

Compared with the normal mode:

- Tags inside `<template>` match, elements that HTML implies (such as `tbody`) do not, and repeated or misnested tags count as written.
- Attribute, class and ID selectors decode character references before comparing, as the normal mode does: `[href="?a=1&b=2"]` matches `href="?a=1&amp;b=2"`.
- As in the normal mode without `--encoding`, input has to be UTF-8. At the first byte that is not, the input fails with exit code `2`, after the values before it were printed.
- As in the normal mode without `--encoding`, a charset declared by `meta` is ignored.
- Files are read one after another, and `-j` has no effect.
- The parser holds at most 64 MiB. With a class, ID or attribute selector that names no tag, such as `.row`, the attributes of every tag count toward it. See [the streaming limits](streaming.md#errors-and-limits).

`--stream` needs `-a` and a positional selector, and prints plain text only. It cannot be combined with `-s`, `-1`, `-o json|csv|html`, `--url`, `--encoding`, `-i`, `--explain`, or `--xml`.

## Step 6: fetch from a URL

```bash
scrape -u https://example.com title
scrape -u https://example.com --timeout 10 'h1'
scrape -u https://example.com --encoding windows-1251 'h1'
```

The page is decoded as a browser would: by a byte order mark, else the `charset` in the `Content-Type` header, else a `<meta charset>` declaration, else as UTF-8 if valid and as windows-1252 if not. `--encoding` with a label overrides the header and `meta`, for a server that declares the wrong charset. A header charset that cannot be honored, and XML with bytes that are invalid in its encoding, fail with exit code `2`. In HTML such bytes become U+FFFD and the run goes on. The [exact rules](../reference/cli-options.md#fetching-urls) are in the reference.

`--url` replaces file input, so combining it with files is an error. The fetch fails (exit code `2`) when the server answers with status 400 or above, the timeout expires, or the body is larger than 10 MiB. `--timeout` is in seconds (default 30, at most 86400). A redirect from `https` to plain `http` is refused. URL support is the `url` feature of `scrape-cli`, enabled by default.

An HTTP or HTTPS proxy set in `ALL_PROXY`, `HTTPS_PROXY` or `HTTP_PROXY`, or their lowercase forms, is used; they are checked in that order, whatever the URL scheme, and `NO_PROXY` excludes hosts. A plain `http` URL is forwarded to the proxy instead of being tunnelled with `CONNECT`, so an error answer from the proxy is reported as the response status. `https` URLs are still tunnelled. SOCKS proxies are not supported: when the variable in effect names one, or holds a value that cannot be parsed as a proxy address, the fetch fails with exit code `2` unless `NO_PROXY` excludes the host. An empty variable counts as unset. A redirect from such an excluded host is not followed and also fails.

## Step 7: use it in pipelines

```bash
# NUL-delimited output for xargs -0, safe for values with spaces
scrape -0 -a href a page.html | xargs -0 -n1 echo

# Quiet mode hides error messages; rely on the exit code
scrape -q h1 maybe-missing.html || echo "no heading"

# Hand JSON to another tool
scrape -o json -a href a page.html | jq -r '.[].text'
```

A closed pipe, as in `scrape a page.html | head -1`, is not an error. With `--stream` it also stops the reading, so endless input ends.

## Debug a selector

`--explain` prints specificity and notes without reading any input:

```bash
scrape --explain 'li.product > a'
# Selector: li.product > a
# Specificity: (0, 1, 2)
# Description: Elements matching a child selector
```

Set `RUST_LOG=debug` to see log lines on standard error. A URL fetch logs the host only, never the full URL.

## The interactive explorer

`scrape -i` opens a prompt for trying selectors against a document without re-reading the file each time:

```bash
scrape -i                 # load a document with :load or :url
scrape -i page.html       # start with page.html loaded
```

`scrape -i -u URL` starts with the fetched page. A document that cannot be loaded exits with code `2`. Extraction options such as `-s` or `-o` cannot be combined with `-i`.

```text
> :load page.html
Loaded 352 bytes of HTML
> li.product a
[1] <a> Widget
[2] <a> Gadget
> :count li.product
2 matches
> :tree
```

| Command | Action |
|---------|--------|
| `:load <file>` | Parse a file |
| `:url <url>` | Fetch and parse a URL |
| `:count <selector>` | Print the number of matches |
| `:tree` | Print the elements as an indented outline (first 100) |
| `:explain <selector>` | Explain a selector |
| `:history` | List earlier input |
| `:help`, `:quit` | Help and exit (also `:h`, `:q`) |

Anything else is treated as a selector and run against the loaded document; each match is listed on one line.

In a terminal the line can be edited, and Up recalls the earlier lines of the session. Ctrl-C drops the line and Ctrl-D exits. Nothing is written to disk.

## Exit codes

| Code | Meaning |
|------|---------|
| `0` | Success, matches found |
| `1` | No matches, or no matched element has the `-a` attribute |
| `2` | Runtime error: invalid selector, unreadable file or URL, document over a parse limit (nesting depth, attributes per tag, extra nodes), conflicting options |
| `4` | Argument validation error, such as no selector given or a repeated `--select` name |

The full option list is in [CLI Options and Exit Codes](../reference/cli-options.md).

## What's Next

Scripts that handle many documents often need the library API. [Batch and Parallel Parsing](batch.md) shows how to parse many documents on all cores from Rust, Python, or Node.js.
