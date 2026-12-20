# From BeautifulSoup (Python)

BeautifulSoup is friendly and flexible; scrape-rs is stricter and smaller. The core idea is the same: parse, find, read. The biggest change is that you describe elements with **CSS selectors** instead of `find(name, class_=..., attrs=...)` keyword filters. The code below was checked against `beautifulsoup4` 4.15 and `fast-scrape` 0.3.

## Prerequisites

- [Migration Overview](overview.md) and the [Python guide](../bindings/python.md).

## Concept map

| BeautifulSoup | scrape-rs |
|---------------|-----------|
| `BeautifulSoup(html, "html.parser")` | `Soup(html)` (no parser choice: always HTML5) |
| `soup.find("li", class_="product")` | `soup.find("li.product")` |
| `soup.find("li", attrs={"data-id": "2"})` | `soup.find("li[data-id='2']")` |
| `soup.find(id="main")` | `soup.find("#main")` |
| `soup.find_all("li")` | `soup.find_all("li")` |
| `soup.select("li > a")` | `soup.select("li > a")` or `find_all` |
| `soup.select_one("li a")` | `soup.find("li a")` |
| `tag.get_text()`, `tag.text` | `tag.text` |
| `tag.get_text(strip=True)` | `tag.text.strip()` |
| `tag.get("href")` | `tag.get("href")` |
| `tag["href"]` | `tag["href"]` (raises `KeyError` if missing) |
| `tag.has_attr("x")` | `tag.has_attr("x")` |
| `tag.attrs` | `tag.attrs` (all values are strings) |
| `tag["class"]` (a list) | `tag.classes` (a list), `tag.get("class")` (one string) |
| `tag.name` | `tag.name` |
| `str(tag)` | `str(tag)` or `tag.outer_html` |
| `tag.decode_contents()` | `tag.inner_html` |
| `tag.parent` | `tag.parent` |
| `tag.children` | `tag.children` (elements only) |
| `tag.find_next_sibling()` | `tag.next_sibling` |
| `tag.find_previous_sibling()` | `tag.prev_sibling` |
| `tag.find_parent("ul")` | `tag.closest("ul")` |
| `tag.find_all("li", recursive=False)` | `tag.children_by_name("li")` |
| `soup.title.string` | `soup.title` |

## Side by side

**BeautifulSoup**

```python
from bs4 import BeautifulSoup

soup = BeautifulSoup(html, "html.parser")
for li in soup.find_all("li", class_="product"):
    a = li.find("a")
    print(a.get_text(strip=True), a.get("href"), li["data-id"])
```

**scrape-rs**

```python
from scrape_rs import Soup

soup = Soup(html)
for li in soup.find_all("li.product"):
    a = li.find("a")
    print(a.text.strip(), a.get("href"), li["data-id"])
```

With `html` holding `<li class="product" data-id="1"><a href="/widget">Widget</a></li>`, both print `Widget /widget 1`.

## Things that behave differently

### Text and whitespace

`get_text()` in BeautifulSoup keeps whitespace-only strings, so `<a>Widget</a> <span>$19.99</span>` gives `Widget $19.99`. scrape-rs drops that text by default and gives `Widget$19.99`. Use `text_nodes()` to rebuild the separator, similar to `get_text(" ")`:

```python
li = Soup('<li><a>Widget</a> <span>$19.99</span></li>').find("li")

print(li.text)                    # Widget$19.99
print(" ".join(li.text_nodes()))  # Widget $19.99
```

Or keep the original whitespace with `SoupConfig(preserve_whitespace=True)` ([Configuration](../intermediate/configuration.md)).

### Classes

BeautifulSoup treats `class` as multi-valued and returns a list. scrape-rs treats it like any attribute, a string, and offers `classes`:

```python
li = Soup('<li class="product featured">x</li>').find("li")

print(li.get("class"))    # product featured
print(li.classes)         # ['product', 'featured']
print(li.has_class("featured"))  # True
```

### Missing things

`find` returns `None` for "no match" in both libraries. scrape-rs additionally raises `ValueError` for an invalid selector, so a typo cannot masquerade as "not found". Do not wrap lookups in `try/except`; test with `is None`:

```python
link = soup.find("a.buy")
if link is None:
    ...
```

Do not write `if link:`: a `Tag` without child elements is falsy in scrape-rs.

### Searching by text, regexes, and functions

BeautifulSoup accepts `string="..."`, regular expressions, and callables as filters. scrape-rs has only CSS selectors, so filter in Python:

```python
import re

soup = Soup('<a href="/a/1">One</a><a href="/b/2">Two</a>')
matching = [a for a in soup.find_all("a") if re.match(r"/a/", a.get("href") or "")]
print([a.text for a in matching])  # ['One']
```

CSS can express a lot of this directly, for example `a[href^="/a/"]`.

### Siblings

`find_next_sibling("span")` filters by name. scrape-rs has `next_sibling` for the next element and `next_siblings` for all following elements; filter them in code:

```python
dt = Soup("<dl><dt>Weight</dt><dd>2 kg</dd></dl>").find("dt")
print(dt.next_sibling.text)  # 2 kg

dd = next((s for s in dt.next_siblings if s.name == "dd"), None)
```

Or select it directly with the adjacent-sibling combinator: `soup.find("dt + dd")`.

## Not supported

- Modifying the tree: `append`, `insert`, `decompose`, `replace_with`, `.string = ...`. The tree is read-only.
- `prettify()` and `NavigableString` objects. `text_nodes()` gives plain `str`.
- Choosing a parser (`lxml`, `html5lib`). scrape-rs has exactly one.
- Input as `bytes` or file objects: pass `str`, or use `Soup.from_file(path)`.

## What's Next

Node.js teams can read [From Cheerio](from-cheerio.md); otherwise continue to the [Reference](../reference/feature-flags.md).
