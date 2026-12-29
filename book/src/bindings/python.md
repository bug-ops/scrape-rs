# Python

The `fast-scrape` package brings the Rust core to Python 3.11 and later through PyO3. The API is Pythonic: properties instead of getters, `None` for absence, `ValueError` for bad input, dict-like attribute access. This chapter is the one-page tour.

## Install and import

```bash
pip install fast-scrape
```

```python
from scrape_rs import Soup, SoupConfig, compile_selector, parse_batch, parse_batch_bytes
import scrape_rs

print(scrape_rs.__version__)  # 0.3.0
```

The distribution is called `fast-scrape`, the import name is `scrape_rs`. Wheels use the stable `abi3` interface, and free-threaded Python 3.15t is supported. They are published for Linux (glibc and musl, x86_64 and aarch64), macOS (x86_64 and aarch64), and Windows (x86_64 and arm64). The package includes type stubs (`py.typed`), so editors and `mypy` understand the API. It is currently classified as Alpha on PyPI.

## A complete example

```python
from scrape_rs import Soup

html = """
<ul class="products">
  <li class="product" data-id="1"><a href="/widget">Widget</a><span class="price">$19.99</span></li>
  <li class="product" data-id="2"><a href="/gadget">Gadget</a><span class="price">$24.50</span></li>
</ul>
"""

soup = Soup(html)

for item in soup.find_all("li.product"):
    link = item.find("a")
    print(item["data-id"], link.text, link.get("href"), item.find(".price").text)
# 1 Widget /widget $19.99
# 2 Gadget /gadget $24.50
```

## Properties versus methods

Anything that is a value is a property (no parentheses); anything that takes an argument is a method.

| `Soup` | Kind | `Tag` | Kind |
|--------|------|-------|------|
| `root`, `title`, `text` | property | `name`, `text`, `inner_html`, `outer_html` | property |
| `find`, `find_all`, `select` | method | `attrs`, `classes` | property |
| `find_compiled`, `select_compiled` | method | `parent`, `children`, `next_sibling`, `prev_sibling` | property |
| `select_text`, `select_attr`, `get_text(separator="", strip=False)` | method | `descendants`, `ancestors`, `parents`, `siblings`, `next_siblings`, `prev_siblings` | property |
| `to_html()` | method | `get(name, default=None)`, `has_attr(name)`, `has_class(name)`, `closest(sel)`, `matches(sel)` | method |
| `Soup.parse_fragment(...)`, `Soup.parse_fragment_bytes(...)`, `Soup.parse_xml(...)`, `Soup.from_file(...)`, `Soup.from_bytes(...)` | static method | `find`, `find_all`, `select`, `select_text`, `select_attr`, `get_text`, `text_nodes()` | method |
| `encoding` | property | | |

Note `text_nodes()` is a method in Python, whereas JavaScript exposes the same data as the property `textNodes`.

## Pythonic conveniences

`Tag` behaves like a read-only mapping and a container:

```python
link = soup.find("a")

link["href"]          # '/widget'; raises KeyError if missing
link.get("href")      # '/widget'; None if missing
link.get("rel", "")   # '': any object can be the default
"href" in link        # True
len(link)             # number of child elements
[c.name for c in link]  # iterate child elements
link == soup.find("a")  # True: same element, same document
{link, soup.find("a")}  # a set of one: Tag is hashable
str(link)             # outer HTML
repr(link)            # Tag('a')
```

`Soup` supports `len(soup)` (the number of nodes), `str(soup)` (the HTML), and `repr(soup)`.

A `Tag` is always truthy, also without child elements. A `Soup` defines only `__len__`, so an empty document is falsy.

## Errors

| Situation | Exception |
|-----------|-----------|
| Invalid selector | `ValueError("invalid selector at line 1, column 4: ...")` |
| Document too deep, or malformed under `strict_mode`, also in `Soup.parse_xml` | `ValueError` |
| HTML tag over `max_attributes`, or more than `max_extra_nodes` extra nodes | `ValueError` |
| File missing or unreadable (`Soup.from_file`) | `ValueError("Failed to read file: ...")` (not `OSError`) |
| `tag["name"]` with no such attribute | `KeyError` |
| `parse_batch` with a failing document | `ValueError("document N: ...")` |

```python
try:
    soup.find("li:hover")
except ValueError as error:
    print(error)  # invalid selector at line 1, column 4: unsupported pseudo-class or pseudo-element
```

## Configuration

```python
from scrape_rs import Soup, SoupConfig

config = SoupConfig(max_depth=64, strict_mode=False, preserve_whitespace=True, include_comments=False)
soup = Soup(html, config)

config.max_depth = 128  # attributes are writable
print(config)           # SoupConfig(max_depth=128, strict_mode=false, ...)

limits = SoupConfig(max_attributes=256, max_extra_nodes=10_000)  # for untrusted input
```

`Soup.from_file(path, config=None)` and `Soup.parse_fragment(html, context=None, config=None)` take the same object. `from_file` accepts a `str` or any `os.PathLike[str]`, such as a `pathlib.Path`.

## Batches

```python
from scrape_rs import parse_batch

soups = parse_batch(pages)                # all cores
soups = parse_batch(pages, n_threads=4)   # a private pool of 4 threads
soups = parse_batch(pages, config=SoupConfig(max_depth=64))
```

Parsing releases the GIL, so other Python threads keep running. See [Batch and Parallel Parsing](../advanced/batch.md).

## Bytes, XML and streaming

`Soup.from_bytes(data, encoding=None, *, fallback=None, config=None)` detects the encoding, and `soup.encoding` reports it; see [Parse bytes](../basics/parsing.md#parse-bytes). `Soup.parse_fragment_bytes` does the same for a fragment and `parse_batch_bytes` for many documents, each decided on its own.

```python
from scrape_rs import Soup, parse_batch_bytes

cell = Soup.parse_fragment_bytes(b"<td>\xcf</td>", "windows-1251", context="tr")
soups = parse_batch_bytes([b"<p>a</p>", b"<p>\xcf</p>"], "windows-1251")
```

`Soup.parse_xml(xml, config=None)` reads [XML](../basics/parsing.md#parse-xml) with the names kept as written. `StreamingSoup` rewrites or scans HTML chunk by chunk; see [Streaming Parser](../advanced/streaming.md#python-nodejs-and-webassembly).

## Type hints

The stubs describe the real API, so annotations work as you expect:

```python
from scrape_rs import Soup, Tag

def prices(soup: Soup) -> list[str]:
    return [tag.text for tag in soup.find_all(".price")]

def first_link(tag: Tag) -> str | None:
    link = tag.find("a")
    return link.get("href") if link is not None else None
```

## Not available in Python

- `explain` (use the CLI `--explain`), and end-tag handlers in streaming.
- Modifying the tree.
- `Tag.attr(name)`: Python uses `get` and `tag[name]` instead (Node.js and WebAssembly also offer `attr`).

## What's Next

Node.js developers continue with the [Node.js guide](nodejs.md); to see all languages side by side, jump to [API Parity Across Languages](parity.md).
