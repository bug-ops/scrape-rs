# Extracting Text and Attributes

Finding an element is half the job; the other half is reading what is inside it. This chapter covers text, attributes, classes, HTML fragments, and the two shortcut methods that skip the loop.

## Prerequisites

- [Selecting Elements](selecting.md).

## Text

`text` returns the text of an element **and all its descendants**, concatenated:

**Rust**

```rust
use scrape_core::Soup;

let soup = Soup::parse("<p>Hello <b>big</b> world!</p>");
let p = soup.find("p")?.expect("a paragraph");
assert_eq!(p.text(), "Hello big world!");
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
print(Soup("<p>Hello <b>big</b> world!</p>").find("p").text)  # Hello big world!
```

**Node.js and WebAssembly**

```javascript
console.log(new Soup('<p>Hello <b>big</b> world!</p>').find('p').text); // Hello big world!
```

Character references are decoded: `&amp;` becomes `&` and `&lt;` becomes `<`.

### Separators and stripping

When `text` glues the pieces together, ask for a separator, and optionally strip each piece. A *piece* is a run of adjacent text (comments do not split it). With `strip`, whitespace around each piece is removed and empty pieces are skipped. No separator is added at either end, and the defaults give the same result as `text`.

**Rust** (`Tag::text_with` and `Soup::text_with`):

```rust
use scrape_core::{Soup, TextOptions};

let soup = Soup::parse("<ul> <li> one <b>x</b></li> <li></li> </ul>");
let options = TextOptions::new().separator("|").strip(true);

assert_eq!(soup.text_with(&options), "one|x");
```

**Python** (`Tag.get_text` and `Soup.get_text`):

```python
soup = Soup("<ul> <li> one <b>x</b></li> <li></li> </ul>")
print(soup.get_text("|", strip=True))  # one|x
```

**Node.js and WebAssembly** (`getText`):

```javascript
const soup = new Soup('<ul> <li> one <b>x</b></li> <li></li> </ul>');
console.log(soup.getText({ separator: '|', strip: true })); // one|x
```

### Whitespace

The parser **drops text nodes that contain only whitespace**, and `text` never trims or collapses anything. That combination has a visible effect: the space between two sibling elements disappears.

```rust
use scrape_core::Soup;

let soup = Soup::parse("<li><a>Widget</a> <span>$19.99</span></li>");
let li = soup.find("li")?.expect("a list item");

assert_eq!(li.text(), "Widget$19.99"); // the lone space between </a> and <span> is gone
# Ok::<(), scrape_core::Error>(())
```

Ways to deal with it, from simplest to most precise:

1. **Extract the pieces you need** instead of the parent: `li.find("a")` and `li.find(".price")`.
2. **Use a separator**, as above: `get_text(" ")`.
3. **Join the pieces yourself.** Rust and Python expose `text_nodes` (method in Rust and Python, property `textNodes` in JavaScript), which returns each descendant text node separately.
4. **Keep whitespace-only text** by setting `preserve_whitespace` in the [configuration](../intermediate/configuration.md), then normalize it.

```rust
use scrape_core::Soup;

let soup = Soup::parse("<li><a>Widget</a> <span>$19.99</span></li>");
let li = soup.find("li")?.expect("a list item");

let pieces: Vec<&str> = li.text_nodes().collect();
assert_eq!(pieces, ["Widget", "$19.99"]);
assert_eq!(pieces.join(" "), "Widget $19.99");
# Ok::<(), scrape_core::Error>(())
```

To normalize runs of whitespace in text that does contain it, split and rejoin:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<p>  Many \n   spaces\there </p>");
let p = soup.find("p")?.expect("a paragraph");

let tidy = p.text().split_whitespace().collect::<Vec<_>>().join(" ");
assert_eq!(tidy, "Many spaces here");
# Ok::<(), scrape_core::Error>(())
```

> **Note.** `Soup::text()` (and `soup.text` elsewhere) covers the whole document, so it includes the contents of `<script>` and `<style>` elements and the `<title>`. Select a more specific element, such as `body`, when you want readable text only.

## Attributes

| Task | Rust | Python | Node.js / WebAssembly |
|------|------|--------|-----------------------|
| Read one | `get("href")` returns `Option<&str>` | `get("href")` or `tag["href"]` | `get("href")` or `attr("href")` |
| Does it exist? | `has_attr("href")` | `has_attr("href")`, `"href" in tag` | `hasAttr("href")` |
| Read all | `attrs()` returns `Option<&Attributes>` | `attrs` (dict) | `attrs` (object) |
| Classes | `classes()` iterator, `has_class("x")` | `classes` (list), `has_class("x")` | `classes` (array), `hasClass("x")` |

A missing attribute is `None` (Python), `null` (Node.js), or `undefined` (WebAssembly), never an empty string. In Python, `tag["missing"]` raises `KeyError`; use `get` when absence is normal.

```rust
use scrape_core::Soup;

let soup = Soup::parse(r#"<a class="btn  primary" href="/buy" data-sku="42" hidden>Buy</a>"#);
let a = soup.find("a")?.expect("a link");

assert_eq!(a.get("href"), Some("/buy"));
assert_eq!(a.get("data-sku"), Some("42"));
assert_eq!(a.get("target"), None);
assert!(a.has_attr("hidden"));
assert_eq!(a.get("hidden"), Some("")); // a bare attribute has an empty value

assert!(a.has_class("primary"));
assert_eq!(a.classes().collect::<Vec<_>>(), ["btn", "primary"]); // split on ASCII whitespace
# Ok::<(), scrape_core::Error>(())
```

Attribute values are decoded too (`href="/buy?a=1&amp;b=2"` reads as `/buy?a=1&b=2`). Attribute **names** are lowercase, except for the SVG and MathML names that HTML spells in camel case, such as `viewBox`; namespaced ones keep their prefix (`xlink:href`). `attrs` lists attributes in source order; JavaScript objects move integer-like names such as `1` to the front.

## HTML

Use `inner_html` for the markup inside an element and `outer_html` for the element itself. In JavaScript the properties are `innerHTML` and `outerHTML`; in Python they are properties without parentheses.

```rust
use scrape_core::Soup;

let soup = Soup::parse(r#"<div id="box"><b>bold</b> text</div>"#);
let div = soup.find("#box")?.expect("a div");

assert_eq!(div.inner_html(), "<b>bold</b> text");
assert_eq!(div.outer_html(), r#"<div id="box"><b>bold</b> text</div>"#);
# Ok::<(), scrape_core::Error>(())
```

## Shortcuts: `select_text` and `select_attr`

When you want one field from every match, skip the loop:

| Task | Rust | Python | Node.js / WebAssembly |
|------|------|--------|-----------------------|
| Text of every match | `select_text(sel)` | `select_text(sel)` | `selectText(sel)` |
| One attribute of every match | `select_attr(sel, attr)` | `select_attr(sel, attr)` | `selectAttr(sel, attr)` |

`select_attr` keeps position: a match without the attribute yields `None`/`null`/`undefined` in its slot, so the result lines up with the elements.

```rust
use scrape_core::Soup;

let soup = Soup::parse(r#"<a href="/a">A</a><a>B</a><a href="/c">C</a>"#);

assert_eq!(soup.select_text("a")?, ["A", "B", "C"]);
assert_eq!(
    soup.select_attr("a", "href")?,
    [Some("/a".to_string()), None, Some("/c".to_string())]
);
# Ok::<(), scrape_core::Error>(())
```

Both methods also exist on `Tag` and then search inside that element.

## Putting it together: one record per element

When fields belong together, loop over a parent element and read each field from it. This keeps every name next to its own price even when one is missing:

**Rust**

```rust
use scrape_core::Soup;

let soup = Soup::parse(
    r#"<div class="card"><h3>Widget</h3><b>$5</b></div>
       <div class="card"><h3>Gadget</h3></div>"#,
);

let mut rows = Vec::new();
for card in soup.find_all(".card")? {
    let name = card.find("h3")?.map(|t| t.text());
    let price = card.find("b")?.map(|t| t.text());
    rows.push((name, price));
}

assert_eq!(rows[0], (Some("Widget".to_string()), Some("$5".to_string())));
assert_eq!(rows[1], (Some("Gadget".to_string()), None));
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
rows = []
for card in soup.find_all(".card"):
    name = card.find("h3")
    price = card.find("b")
    rows.append((
        name.text if name is not None else None,
        price.text if price is not None else None,
    ))
```

A Python `Tag` is always truthy, also without children, so `name.text if name else None` works as well.

**Node.js and WebAssembly**

```javascript
const rows = soup.findAll('.card').map(card => ({
  name: card.find('h3')?.text,
  price: card.find('b')?.text,
}));
```

## What's Next

You can read data from any element. [Navigating the Tree](navigating.md) shows how to move from one element to its parent, children, and siblings when a selector is not the right tool.
