# Migration Overview

You already scrape with BeautifulSoup, Cheerio, or `scraper`, and you wonder what moving to scrape-rs involves. This chapter answers three questions: what carries over, what does not, and how to migrate without breaking production. The library-specific guides that follow have side-by-side code.

Upgrading an earlier release of scrape-rs instead? See [Upgrading from 0.3 to 0.4](upgrading-to-0.4.md).

## What carries over

- **CSS selectors.** If your code already uses `select` or `$()`, the selectors usually work unchanged.
- **The shape of the API.** Parse once, then `find` / `find_all`, read `text` and attributes, walk to the parent or siblings.
- **Spec-compliant parsing.** scrape-rs follows the HTML5 parsing algorithm, as `html5lib`, Cheerio's default parser (`parse5`), and browsers do, so malformed markup is repaired the same way.

## What changes

| Topic | scrape-rs behavior | Typical effect on migrated code |
|-------|--------------------|---------------------------------|
| Whitespace-only text | Dropped by default | `text` of `<a>x</a> <b>y</b>` is `xy`, not `x y` |
| Text trimming | `text` never trims or collapses | Add `strip()` / `trim()` where you relied on it |
| Class attribute | A single string via `get("class")`; split list via `classes` | BeautifulSoup returns a list from `["class"]` |
| Selector extensions | `:contains()` and `:eq()` are rejected | Use `:-scrape-contains()`, or index the result list (see [selectors](../intermediate/selectors.md)) |
| Mutation | None: the tree is read-only | Rewrite flows that call `append`, `decompose`, `.remove()` |
| Input | Strings, or bytes through `from_bytes` / `fromBytes` / `parse_bytes` | Pass downloaded bytes to the [byte input](../basics/parsing.md#parse-bytes) |
| XML | A separate, explicit parse: [`parse_xml`](../basics/parsing.md#parse-xml) | Do not pass feeds to the HTML parser |
| Absent values | `None` / `null` / `undefined`, never an exception from `find` | Remove `try/except` around lookups |
| Invalid selectors | An error, never a silent empty result | Fix the selector |

## What scrape-rs does not do

- **Modify the document.** There is no `append`, `insert`, `replace_with`, `decompose`, or `.text(newText)`. The [streaming parser](../advanced/streaming.md) rewrites HTML as it passes through.
- **Validate XML.** [`parse_xml`](../basics/parsing.md#parse-xml) reads XML without DTD or schema support.
- **Follow jQuery-only selector extensions** such as `:contains()` or `:first`.
- **Run JavaScript.** Like the others, it parses the HTML it is given. Pages rendered client-side need a browser to produce the final HTML first.

## A safe migration strategy

### 1. Port one extraction function

Start with a function that takes HTML and returns plain data. Keep its signature and replace only its body. That keeps the migration reviewable.

### 2. Compare outputs on real pages

Run old and new code on the same saved pages and compare the **data**, not the library objects. Normalize whitespace before comparing, because that is where the libraries differ most:

```python
import re
from bs4 import BeautifulSoup
from scrape_rs import Soup

def norm(text: str) -> str:
    return re.sub(r"\s+", " ", text).strip()

def old(html: str) -> list[str]:
    return [norm(li.get_text()) for li in BeautifulSoup(html, "html.parser").select("li.product")]

def new(html: str) -> list[str]:
    return [norm(t) for t in Soup(html).select_text("li.product")]

for path in saved_pages:
    html = open(path, encoding="utf-8").read()
    assert old(html) == new(html), path
```

When texts differ only by a missing space between elements, set `preserve_whitespace` in a [configuration](../intermediate/configuration.md) or join `text_nodes`.

### 3. Roll out behind a switch

Select the implementation by an environment variable or flag, run both on a sample of traffic, and log disagreements before you remove the old code.

### 4. Remove the old dependency

When the outputs agree on your corpus, delete the old library and its parser dependencies (`lxml`, `html5lib`).

## Choose your guide

| You use | Read |
|---------|------|
| `scraper` (Rust) | [From scraper](from-scraper.md) |
| BeautifulSoup (Python) | [From BeautifulSoup](from-beautifulsoup.md) |
| Cheerio (Node.js) | [From Cheerio](from-cheerio.md) |

## Getting help

Search the [FAQ](../reference/faq.md) first. If something behaves unexpectedly, reproduce it with `to_html()` to see what the parser built, then open an issue with the input HTML at [github.com/bug-ops/scrape-rs/issues](https://github.com/bug-ops/scrape-rs/issues).
