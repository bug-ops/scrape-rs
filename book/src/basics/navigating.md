# Navigating the Tree

Selectors answer "which elements look like this?". Navigation answers "what is next to, above, or below this element?". You need it when the thing you can select is a label and the data you want is its neighbor, for example a `<dt>` followed by a `<dd>`.

## Prerequisites

- [Selecting Elements](selecting.md) and [Extracting Text and Attributes](extracting.md).

## The example

```html
<dl id="specs">
  <dt>Weight</dt><dd>2 kg</dd>
  <dt>Color</dt><dd class="hot">Red</dd>
  <dt>Size</dt><dd>Large</dd>
</dl>
```

All navigation methods work on **elements only**. Text and comment nodes are skipped, so "the next sibling" always means the next element.

## Moving around

| Direction | Rust | Python | Node.js / WebAssembly |
|-----------|------|--------|-----------------------|
| Parent | `parent()` | `parent` | `parent` |
| Child elements | `children()` | `children` | `children` |
| Next / previous sibling | `next_sibling()`, `prev_sibling()` | `next_sibling`, `prev_sibling` | `nextSibling`, `prevSibling` |
| All following / preceding siblings | `next_siblings()`, `prev_siblings()` | `next_siblings`, `prev_siblings` | `nextSiblings`, `prevSiblings` |
| All siblings except itself | `siblings()` | `siblings` | `siblings` |
| Every nested element | `descendants()` | `descendants` | `descendants` |
| Ancestors, nearest first | `ancestors()`, `parents()` | `ancestors`, `parents` | `ancestors`, `parents` |
| Nearest matching ancestor | `closest(sel)` | `closest(sel)` | `closest(sel)` |
| Does this element match? | `matches(sel)` | `matches(sel)` | `matches(sel)` |

In Rust the multi-element methods return lazy iterators; in the other languages they return lists. In Python `children`, `siblings`, and the rest are properties, not method calls.

## Read the value next to a label

Find the label with a selector, then step to its sibling:

**Rust**

```rust
use scrape_core::Soup;
# let html = r#"<dl id="specs"><dt>Weight</dt><dd>2 kg</dd><dt>Color</dt><dd class="hot">Red</dd><dt>Size</dt><dd>Large</dd></dl>"#;

let soup = Soup::parse(html);

for dt in soup.find_all("dt")? {
    let value = dt.next_sibling().map(|dd| dd.text()).unwrap_or_default();
    println!("{} = {}", dt.text(), value);
}

let weight = soup.find("dt")?.and_then(|dt| dt.next_sibling()).map(|dd| dd.text());
assert_eq!(weight.as_deref(), Some("2 kg"));
# Ok::<(), scrape_core::Error>(())
```

Output:

```text
Weight = 2 kg
Color = Red
Size = Large
```

**Python**

```python
for dt in soup.find_all("dt"):
    dd = dt.next_sibling
    print(dt.text, "=", dd.text if dd is not None else "")
```

**Node.js and WebAssembly**

```javascript
for (const dt of soup.findAll('dt')) {
  console.log(dt.text, '=', dt.nextSibling?.text ?? '');
}
```

When the relationship is fixed in the markup, a selector is often shorter: `dt + dd` selects every `<dd>` that directly follows a `<dt>`.

## Walk up: parents and `closest`

`ancestors` lists the chain from the direct parent up to `html`. `closest` stops at the first ancestor that matches a selector, which is handy when you find a small element and need its container:

```rust
use scrape_core::Soup;
# let html = r#"<dl id="specs"><dt>Weight</dt><dd>2 kg</dd><dt>Color</dt><dd class="hot">Red</dd><dt>Size</dt><dd>Large</dd></dl>"#;

let soup = Soup::parse(html);
let hot = soup.find("dd.hot")?.expect("a hot value");

let chain: Vec<String> = hot.ancestors().filter_map(|t| t.name().map(str::to_owned)).collect();
assert_eq!(chain, ["dl", "body", "html"]);

let list = hot.closest("dl")?.expect("an enclosing dl");
assert_eq!(list.get("id"), Some("specs"));

// closest() starts at the parent: the element itself never matches
assert!(hot.closest("dd")?.is_none());
# Ok::<(), scrape_core::Error>(())
```

> **Note.** Unlike the DOM method `Element.closest()` in browsers, `closest` here does not consider the element itself.

## Test an element

`matches` answers whether a query over the whole document would return this element, which helps when you branch while walking children. Each call counts siblings afresh, so with `:nth-child` and other counting pseudo-classes, pick many elements with one `select_compiled` query instead:

```rust
use scrape_core::Soup;
# let html = r#"<dl id="specs"><dt>Weight</dt><dd>2 kg</dd><dt>Color</dt><dd class="hot">Red</dd><dt>Size</dt><dd>Large</dd></dl>"#;

let soup = Soup::parse(html);
let hot = soup.find("dd.hot")?.expect("a hot value");

assert!(hot.matches("#specs > dd")?);
assert!(!hot.matches("dt")?);
# Ok::<(), scrape_core::Error>(())
```

## Walk down: children and descendants

`children` returns only direct child elements; `descendants` returns every nested element in document order. Two helpers filter children without a selector:

```rust
use scrape_core::Soup;
# let html = r#"<dl id="specs"><dt>Weight</dt><dd>2 kg</dd><dt>Color</dt><dd class="hot">Red</dd><dt>Size</dt><dd>Large</dd></dl>"#;

let soup = Soup::parse(html);
let list = soup.find("#specs")?.expect("the list");

assert_eq!(list.children().count(), 6);
assert_eq!(list.descendants().count(), 6); // no deeper nesting in this list

assert_eq!(list.children_by_name("dd").count(), 3); // tag name, ASCII case-insensitive
assert_eq!(list.children_by_class("hot").count(), 1);
# Ok::<(), scrape_core::Error>(())
```

## Siblings before and after

```rust
use scrape_core::Soup;
# let html = r#"<dl id="specs"><dt>Weight</dt><dd>2 kg</dd><dt>Color</dt><dd class="hot">Red</dd><dt>Size</dt><dd>Large</dd></dl>"#;

let soup = Soup::parse(html);
let hot = soup.find("dd.hot")?.expect("a hot value");

let after: Vec<String> = hot.next_siblings().map(|t| t.text()).collect();
assert_eq!(after, ["Size", "Large"]);

// previous siblings come nearest first
let before: Vec<String> = hot.prev_siblings().map(|t| t.text()).collect();
assert_eq!(before, ["Color", "2 kg", "Weight"]);

assert_eq!(hot.siblings().count(), 5);
# Ok::<(), scrape_core::Error>(())
```

## Compare elements

Two `Tag` values are equal when they point at the same element of the same document. In Rust and Python this works as expected; in Node.js and WebAssembly each property access creates a new wrapper object, so `===` is always `false` for two lookups of the same element. Compare something stable instead, such as an `id` attribute.

## What's Next

You have the full basic toolkit. The next part goes deeper: [CSS Selector Support](../intermediate/selectors.md) lists exactly what the selector engine accepts and rejects.
