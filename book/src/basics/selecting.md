# Selecting Elements

Selecting is the heart of scraping: you describe what you want with a CSS selector, and scrape-rs returns the matching elements. This chapter covers the three query methods, the everyday selector syntax, and how to handle "no match".

## Prerequisites

- A parsed `Soup` from [Parsing HTML](parsing.md).

## The three query methods

| You want | Rust | Python | Node.js / WebAssembly |
|----------|------|--------|-----------------------|
| The first match | `find(sel)` | `find(sel)` | `find(sel)` |
| Every match | `find_all(sel)` | `find_all(sel)` | `findAll(sel)` |
| Every match (alias) | `select(sel)` | `select(sel)` | `select(sel)` |

`select` and `find_all` are the same method under two names; use whichever reads better to you. Matches always come back in **document order**, even when you use a selector list such as `h1, h2`.

The examples below use this page:

```html
<div id="catalog">
  <h2>Tools</h2>
  <ul class="items">
    <li class="item featured">Hammer</li>
    <li class="item">Saw</li>
    <li class="item sale">Drill</li>
  </ul>
</div>
```

**Rust**

```rust
use scrape_core::Soup;
# let html = r#"<div id="catalog"><h2>Tools</h2><ul class="items"><li class="item featured">Hammer</li><li class="item">Saw</li><li class="item sale">Drill</li></ul></div>"#;

let soup = Soup::parse(html);

let first = soup.find("li.item")?.expect("at least one item");
assert_eq!(first.text(), "Hammer");

let all = soup.find_all("li.item")?;
let names: Vec<String> = all.iter().map(|li| li.text()).collect();
assert_eq!(names, ["Hammer", "Saw", "Drill"]);
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
soup = Soup(html)

print(soup.find("li.item").text)                    # Hammer
print([li.text for li in soup.find_all("li.item")]) # ['Hammer', 'Saw', 'Drill']
```

**Node.js and WebAssembly**

```javascript
const soup = new Soup(html);

console.log(soup.find('li.item').text);                    // Hammer
console.log(soup.findAll('li.item').map(li => li.text));   // [ 'Hammer', 'Saw', 'Drill' ]
```

## Selectors you will use every day

| Pattern | Example | Matches |
|---------|---------|---------|
| Tag | `li` | every `<li>` |
| Class | `.item` | elements with class `item` |
| Several classes | `.item.sale` | elements with both classes |
| ID | `#catalog` | the element with that `id` |
| Tag and class | `li.featured` | `<li>` elements with class `featured` |
| Attribute exists | `a[href]` | links that have an `href` |
| Attribute equals | `input[type="text"]` | exact attribute value |
| Descendant | `div li` | any `<li>` somewhere inside a `<div>` |
| Direct child | `ul > li` | `<li>` elements whose parent is the `<ul>` |
| Next sibling | `h2 + ul` | a `<ul>` right after an `<h2>` |
| Any element | `*` | every element |
| List | `h1, h2` | elements matching either selector |
| Position among siblings | `li:first-child`, `li:nth-child(2)` | positional matches |
| Direct child of a `Tag` | `:scope > li` | children of the element you query from |
| Negation | `li:not(.sale)` | elements that do not match the inner selector |

```rust
use scrape_core::Soup;
# let html = r#"<div id="catalog"><h2>Tools</h2><ul class="items"><li class="item featured">Hammer</li><li class="item">Saw</li><li class="item sale">Drill</li></ul></div>"#;
let soup = Soup::parse(html);

let texts = |selector: &str| -> Result<Vec<String>, scrape_core::QueryError> {
    Ok(soup.find_all(selector)?.iter().map(|t| t.text()).collect())
};

assert_eq!(texts("li.item.sale")?, ["Drill"]);
assert_eq!(texts("#catalog > ul > li")?, ["Hammer", "Saw", "Drill"]);
assert_eq!(texts("li:not(.sale):not(.featured)")?, ["Saw"]);
assert_eq!(texts("li:first-child")?, ["Hammer"]);
assert_eq!(texts("h2, li.sale")?, ["Tools", "Drill"]);
# Ok::<(), scrape_core::QueryError>(())
```

The complete list, including what is not supported (`:has()`, `:is()`, pseudo-elements), is in [CSS Selector Support](../intermediate/selectors.md).

> **Warning.** Quote attribute values that are not plain identifiers. `[data-id="7"]` works; `[data-id=7]` is rejected because `7` is not a valid CSS identifier.

## Handle "no match"

A valid selector that matches nothing is normal, not an error:

**Rust**

```rust
use scrape_core::Soup;

let soup = Soup::parse("<p>text</p>");

match soup.find("table")? {
    Some(table) => println!("found: {}", table.text()),
    None => println!("no table on this page"),
}
assert!(soup.find_all("table")?.is_empty());
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
table = soup.find("table")
if table is None:
    print("no table on this page")
```

Compare with `is None`: `find` returns `None` for no match, and a found `Tag` is always truthy.

**Node.js and WebAssembly**

```javascript
const table = soup.find('table');
if (table == null) { // null in Node.js, undefined in WebAssembly
  console.log('no table on this page');
}
```

`findAll` returns an empty array when nothing matches.

## Narrow the search

Start from an element to search inside it. This keeps queries short and avoids matching things elsewhere on the page:

```rust
use scrape_core::Soup;

let soup = Soup::parse(
    "<section id='a'><span>A1</span></section><section id='b'><span>B1</span><span>B2</span></section>",
);

let section = soup.find("#b")?.expect("section b");
let spans = section.find_all("span")?;
assert_eq!(spans.len(), 2);
assert_eq!(soup.find_all("span")?.len(), 3);
# Ok::<(), scrape_core::Error>(())
```

One subtlety: a selector run from an element is still matched against the whole tree, so ancestors outside that element can take part in combinators. `section.find("body span")` finds the spans even though `body` is outside `section`. The results are always limited to the element's descendants.

## What's Next

You can find elements. Next, [Extracting Text and Attributes](extracting.md) shows how to read the data inside them.
