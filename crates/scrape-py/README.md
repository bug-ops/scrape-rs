# fast-scrape

[![PyPI](https://img.shields.io/pypi/v/fast-scrape)](https://pypi.org/project/fast-scrape)
[![Python](https://img.shields.io/pypi/pyversions/fast-scrape)](https://pypi.org/project/fast-scrape)
[![License](https://img.shields.io/pypi/l/fast-scrape)](../../LICENSE-MIT)

HTML parsing with CSS selectors, powered by Rust.

## Installation

```bash
pip install fast-scrape
```

<details>
<summary>Alternative package managers</summary>

```bash
# uv (recommended)
uv pip install fast-scrape

# Poetry
poetry add fast-scrape

# Pipenv
pipenv install fast-scrape
```

</details>

**Important:** Requires Python 3.11 or later, including 3.15. Wheels use the stable ABI: `abi3` for the standard build, and
`abi3t` for free-threaded CPython 3.15 and later (`3.15t`). No wheels are published for `3.13t` or `3.14t`.
Wheels cover Linux (glibc and musl, x86_64 and aarch64), macOS (x86_64 and arm64), and Windows (x86_64 and arm64).

## Quick start

```python
from scrape_rs import Soup

soup = Soup("<html><body><div class='content'>Hello, World!</div></body></html>")

div = soup.find("div")
print(div.text)  # Hello, World!
```

## Usage

<details open>
<summary><strong>Find elements</strong></summary>

```python
from scrape_rs import Soup

soup = Soup(html)

# Find first element by tag
div = soup.find("div")

# Find all elements
divs = soup.find_all("div")

# CSS selectors
for el in soup.select("div.content > p"):
    print(el.text)
```

</details>

<details>
<summary><strong>Element properties</strong></summary>

```python
element = soup.find("a")

text = element.text  # Get text content
html = element.inner_html  # Get inner HTML
href = element.get("href")  # Get attribute
```

</details>

<details>
<summary><strong>Selectors and text</strong></summary>

```python
from scrape_rs import Soup

soup = Soup('<ul> <li class="x"><a href="/a">Buy</a></li> <li>Help</li> </ul>')

print(len(soup.find_all("li:has(a)")))  # 1
print(soup.select_attr('a:-scrape-contains("Buy")', "href"))  # ['/a']
print(soup.get_text("|", strip=True))  # Buy|Help
```

</details>

<details>
<summary><strong>Bytes in any encoding</strong></summary>

```python
from scrape_rs import Soup

soup = Soup.from_bytes(b"<p>\xcf</p>", "windows-1251")
print(soup.find("p").text)  # П
print(soup.encoding.source)  # caller
```

</details>

<details>
<summary><strong>XML</strong></summary>

```python
from scrape_rs import Soup

feed = Soup.parse_xml("<rss><item><media:title>a</media:title></item></rss>")
print(feed.find("item > media\\:title").text)  # a
```

Names keep their case and selectors match them ignoring ASCII case. A prefix is part of the name and is escaped.

</details>

<details>
<summary><strong>Streaming</strong></summary>

```python
from scrape_rs import StreamingSoup

stream = StreamingSoup()
stream.on_element("a", lambda el: el.set_attribute("rel", "noopener"))

output = stream.write(b"<a href=/x>L") + stream.write(b"</a>") + stream.end()
print(output)  # b'<a href=/x rel="noopener">L</a>'
```

A handler's element is valid only inside the handler. The stream holds at most 64 MiB (`max_memory`); at the limit it
fails, or copies the rest through with `pass_through_on_memory_limit=True`. It matches start tags as written, not a
parsed document, so combinators are rejected. `on_end_tag`, `on_doctype`, `on_comment`, `on_document_end` and `on_pass_through`
handle end tags, the document and the switch to pass-through. See the [streaming guide](https://github.com/bug-ops/scrape-rs/blob/main/book/src/advanced/streaming.md).

</details>

<details>
<summary><strong>Parse errors and strict mode</strong></summary>

`Soup(...)` raises `ValueError` when the document nests deeper than `max_depth` (default 512), has a tag
with more than `max_attributes` attributes (1024) or needs more than `max_extra_nodes` extra nodes
(100000). In strict mode it also raises on malformed HTML, which includes a document without `<!DOCTYPE html>`. Empty input gives
an empty document.

```python
from scrape_rs import Soup, SoupConfig

try:
    Soup("<div></span></div>", SoupConfig(strict_mode=True))
except ValueError as error:
    print(error)
```

</details>

<details>
<summary><strong>Batch processing</strong></summary>

```python
from scrape_rs import parse_batch

# Process multiple documents in parallel
documents = [html1, html2, html3]
soups = parse_batch(documents)

for soup in soups:
    print(soup.find("title").text)
```

**Tip:** Use `parse_batch()` for processing multiple documents. Uses all CPU cores automatically.
It raises `ValueError` for the first document that fails to parse and names its index.

</details>

<details>
<summary><strong>Type hints</strong></summary>

Full IDE support with type stubs:

```python
from scrape_rs import Soup, Tag


def extract_links(soup: Soup) -> list[str]:
    return [a.get("href") for a in soup.select("a[href]")]
```

</details>

## Built on Servo and Cloudflare

**Parsing & Selection (Servo browser engine):**
- [html5ever](https://crates.io/crates/html5ever) — Spec-compliant HTML5 parser
- [selectors](https://crates.io/crates/selectors) — CSS selector matching engine

**Streaming Parser (Cloudflare):**
- [lol_html](https://github.com/cloudflare/lol_html) — High-performance streaming HTML parser with an event-driven API

## Documentation

- [User guide](https://bug-ops.github.io/scrape-rs/)
- [Upgrading from 0.3 to 0.4](https://bug-ops.github.io/scrape-rs/migration/upgrading-to-0.4.html)

## Related packages

| Platform | Package |
|----------|---------|
| Rust | [`scrape-core`](https://crates.io/crates/scrape-core) |
| Node.js | [`@fast-scrape/node`](https://www.npmjs.com/package/@fast-scrape/node) |
| WASM | [`@fast-scrape/wasm`](https://www.npmjs.com/package/@fast-scrape/wasm) |

## License

MIT OR Apache-2.0
