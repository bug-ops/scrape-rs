# From scraper (Rust)

`scraper` and scrape-rs share ancestry: both build on Servo's `html5ever` and `selectors` crates. If you use `scraper`, the migration is mostly mechanical. What you gain is a shorter API, selectors you do not have to pre-parse, and the same engine in Python, Node.js, WebAssembly, and a CLI. The comparison below was checked against `scraper` 0.29 and `scrape-core` 0.3.

## Prerequisites

- [Migration Overview](overview.md).

## Concept map

| scraper | scrape-rs |
|---------|-----------|
| `Html::parse_document(html)` | `Soup::parse(html)` |
| `Html::parse_fragment(html)` | `Soup::parse_fragment(html)` |
| `Selector::parse("a").unwrap()` | the selector string itself, or `CompiledSelector::compile("a")?` |
| `document.select(&sel)` | `soup.find_all("a")?` or `soup.select("a")?` |
| `document.select(&sel).next()` | `soup.find("a")?` |
| `ElementRef` | `Tag<'_>` (`Copy`) |
| `el.text().collect::<String>()` | `el.text()` |
| `el.value().attr("href")` | `el.get("href")` |
| `el.value().name()` | `el.name()` (returns `Option<&str>`) |
| `el.value().classes()` | `el.classes()` |
| `el.inner_html()` | `el.inner_html()` |
| `el.html()` | `el.outer_html()` |
| `el.select(&sel)` | `el.find_all("a")?` |
| `el.parent()` | `el.parent()` (a `Tag`, not a tree node) |

## Side by side

**scraper**

```rust,ignore
use scraper::{Html, Selector};

let document = Html::parse_document(html);
let item_selector = Selector::parse("li.product").unwrap();
let link_selector = Selector::parse("a").unwrap();

for item in document.select(&item_selector) {
    let link = item.select(&link_selector).next();
    let name: String = link.map(|a| a.text().collect()).unwrap_or_default();
    let href = link.and_then(|a| a.value().attr("href"));
    println!("{name} {href:?}");
}
```

**scrape-rs**

```rust
use scrape_core::Soup;

let html = r#"<ul><li class="product"><a href="/widget">Widget</a></li><li class="product"><a>Gadget</a></li></ul>"#;
let soup = Soup::parse(html);

let mut rows = Vec::new();
for item in soup.find_all("li.product")? {
    let link = item.find("a")?;
    let name = link.map(|a| a.text()).unwrap_or_default();
    let href = link.and_then(|a| a.get("href").map(str::to_owned));
    rows.push((name, href));
}

assert_eq!(rows, [("Widget".to_string(), Some("/widget".to_string())), ("Gadget".to_string(), None)]);
# Ok::<(), scrape_core::QueryError>(())
```

Three differences stand out:

1. **`get` borrows from the `Tag` value.** `tag.get("href")` returns `Option<&str>` tied to that `Tag` variable, so inside a closure that takes the `Tag` by value you must copy the string out (`.map(str::to_owned)`), where `scraper`'s `attr` returns a reference into the document.
2. **Selector errors move from `Selector::parse` to the query.** `scraper` makes you build a `Selector` first, so an invalid one fails there. In scrape-rs `find` and `find_all` return `Result`; `?` handles invalid selectors. To parse early and reuse, use [`CompiledSelector`](../intermediate/compiled-selectors.md).
3. **`text()` returns a `String`.** In `scraper`, `text()` is an iterator over text pieces that you collect or join.

## Whitespace: the difference you will notice first

`scraper` keeps whitespace-only text nodes. scrape-rs drops them by default. For `<li><a>Widget</a> <span>$19.99</span></li>`:

| Library | `li` text |
|---------|-----------|
| `scraper` | `Widget $19.99` |
| scrape-rs (default) | `Widget$19.99` |
| scrape-rs with `preserve_whitespace` | `Widget $19.99` |

To match `scraper`, turn the option on:

```rust
use scrape_core::{Soup, SoupConfig};

let html = "<li><a>Widget</a> <span>$19.99</span></li>";
let config = SoupConfig::builder().preserve_whitespace(true).build();

let soup = Soup::parse_with_config(html, config)?;
assert_eq!(soup.select_text("li")?, ["Widget $19.99"]);
# Ok::<(), scrape_core::Error>(())
```

Or join the pieces explicitly with `tag.text_nodes()`, which is the closest equivalent to `scraper`'s `text()` iterator:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<li><a>Widget</a> <span>$19.99</span></li>");
let li = soup.find("li")?.expect("an li");

let pieces: Vec<&str> = li.text_nodes().collect();
assert_eq!(pieces.join(" "), "Widget $19.99");
# Ok::<(), scrape_core::QueryError>(())
```

## Navigation

`scraper` returns `ego_tree` node references, so moving from a node to an element takes `ElementRef::wrap`. scrape-rs navigation methods return `Tag` directly and only produce elements:

| Task | scraper | scrape-rs |
|------|---------|-----------|
| Parent element | `el.parent().and_then(ElementRef::wrap)` | `el.parent()` |
| Child elements | `el.children().filter_map(ElementRef::wrap)` | `el.children()` |
| Next element sibling | `el.next_siblings().find_map(ElementRef::wrap)` | `el.next_sibling()` |
| Nearest matching ancestor | loop over `ancestors()` | `el.closest("div")?` |

## Selectors

Both engines parse CSS with the Servo `selectors` crate, but scrape-rs enables a smaller set of extensions: it rejects `:has()`, `:is()`, `:where()`, and pseudo-elements. At the time of writing `scraper` accepts `:has()`; if you use it, rewrite the logic in code. Positional pseudo-classes such as `:nth-child(2)` work in `scraper`, but their scrape-rs implementation is currently unreliable; index `children()` instead. [CSS Selector Support](../intermediate/selectors.md) has the details.

## Behavior to re-check after the port

- Whitespace in extracted text (above).
- Attribute and class names: class and ID values are case-sensitive in both.
- Fragments: `parse_fragment` with a single top-level element makes that element the root; several top-level nodes are wrapped in a synthetic `<html>`. See [HTML Fragments](../intermediate/fragments.md).
- Serialization: attribute order in `outer_html()` is not guaranteed.

## What you gain

- The same API and engine in Python, Node.js, and WebAssembly, and a [CLI](../advanced/cli.md) for quick checks.
- [Batch parsing](../advanced/batch.md) on all cores in one call.
- A [streaming parser](../advanced/streaming.md) for documents too large for a tree.

## What's Next

Python teams can read [From BeautifulSoup](from-beautifulsoup.md); otherwise continue to the [Reference](../reference/feature-flags.md).
