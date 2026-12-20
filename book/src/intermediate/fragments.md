# HTML Fragments

Not every piece of HTML is a whole page. An AJAX response, a CMS field, or a table row copied from a template is a **fragment**: markup without `<html>` or `<body>`. This chapter shows how to parse fragments without the wrapper a normal parse adds, and why the parsing context matters for table markup.

## Prerequisites

- [Parsing HTML](../basics/parsing.md).

## Why not just `Soup::parse`?

A normal parse builds a complete document, as a browser would:

```rust
use scrape_core::Soup;

let page = Soup::parse("<span>A</span><span>B</span>");
assert_eq!(
    page.to_html(),
    "<html><head></head><body><span>A</span><span>B</span></body></html>"
);
```

A fragment parse keeps only what you wrote:

**Rust**

```rust
use scrape_core::Soup;

let fragment = Soup::parse_fragment("<p>one</p>");
assert_eq!(fragment.to_html(), "<p>one</p>");

let spans = Soup::parse_fragment("<span>A</span><span>B</span>");
assert_eq!(spans.find_all("span")?.len(), 2);
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
fragment = Soup.parse_fragment("<p>one</p>")
print(fragment.to_html())  # <p>one</p>
```

**Node.js and WebAssembly**

```javascript
const fragment = Soup.parseFragment('<p>one</p>');
console.log(fragment.toHtml()); // <p>one</p>
```

## What `root` is for a fragment

The document's `root` follows the fragment's shape:

- **One top-level element:** that element is the root. `root` of `<p>one</p>` is the `<p>`.
- **Several top-level nodes** (elements, or text next to elements): they are wrapped in a synthetic `<html>` element, so `root` is that wrapper and `to_html()` includes `<html>...</html>`.

```rust
use scrape_core::Soup;

let one = Soup::parse_fragment("<p>x</p>");
assert_eq!(one.root().and_then(|r| r.name().map(str::to_owned)).as_deref(), Some("p"));

let two = Soup::parse_fragment("<p>x</p><p>y</p>");
assert_eq!(two.root().and_then(|r| r.name().map(str::to_owned)).as_deref(), Some("html"));
assert_eq!(two.to_html(), "<html><p>x</p><p>y</p></html>");
```

Queries behave normally in both cases. To work with the pieces, query for them (`find_all("p")`) instead of relying on the root.

## Context: table rows and other special elements

HTML only allows some elements in some places. A `<tr>` is legal inside a table body but not inside `<body>`, so a parser given `<tr><td>A</td></tr>` in a body context drops the tags and keeps only the text. Pass the context element that the fragment would live in:

```rust
use scrape_core::Soup;

let html = "<tr><td>A</td></tr><tr><td>B</td></tr>";

let as_body = Soup::parse_fragment(html);
assert_eq!(as_body.find_all("td")?.len(), 0); // the table tags were discarded

let as_rows = Soup::parse_fragment_with_context(html, "tbody");
assert_eq!(as_rows.select_text("td")?, ["A", "B"]);
# Ok::<(), scrape_core::Error>(())
```

The context is a tag name; the default is `"body"`. Useful values are `"table"`, `"tbody"`, `"tr"` (for `<td>` cells), and `"select"` (for `<option>`). In Python the context is the second argument, `Soup.parse_fragment(html, "tbody")`; in JavaScript it is `Soup.parseFragment(html, 'tbody')`.

## Configuration and errors

A fragment parse takes the same settings as a document parse. In Rust, `Soup::parse_fragment_with_config(html, context, config)` returns a `Result`, while `parse_fragment` and `parse_fragment_with_context` never fail (a fragment nested beyond the limit becomes an empty document). Python, Node.js, and WebAssembly accept `config` as the last argument and raise on errors, as the constructors do. See [Configuration](configuration.md).

Empty or whitespace-only fragments give an empty document, just like full documents.

## What's Next

You now know the whole library API. The next part puts it to work at scale, starting with the [command-line tool](../advanced/cli.md), which needs no code at all.
