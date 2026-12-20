# Core Concepts

This chapter explains the fundamental concepts behind scrape-rs.

## Document Object Model (DOM)

When you parse HTML, scrape-rs builds a Document Object Model (DOM) - a tree representation of the HTML structure.

```html
<html>
  <body>
    <div class="container">
      <h1>Title</h1>
      <p>Paragraph</p>
    </div>
  </body>
</html>
```

This becomes:

```text
Document
└── html
    └── body
        └── div.container
            ├── h1 ("Title")
            └── p ("Paragraph")
```

### Arena Allocation

scrape-rs uses arena allocation for DOM nodes, which provides:

- **Fast allocation**: All nodes allocated in contiguous memory
- **No reference counting**: Zero overhead compared to `Rc<RefCell<T>>`
- **Cache-friendly**: Better CPU cache utilization
- **Safe lifetimes**: Rust's borrow checker prevents dangling references

### Node Types

The DOM contains three types of nodes:

1. **Element nodes**: HTML tags (`<div>`, `<span>`, etc.)
2. **Text nodes**: Raw text content
3. **Comment nodes**: HTML comments (if `include_comments` is enabled)

## Parsing Modes

scrape-rs offers two parsing approaches:

### DOM Parser

The default parser builds the entire document tree in memory:

```rust
let soup = Soup::parse(html);
```

Best for:
- Documents under 10MB
- Random access to elements
- Tree navigation (parent, siblings)
- Multiple queries on the same document

Memory usage: O(n) where n is document size

### Streaming Parser

The streaming parser (Rust only, `streaming` feature) processes HTML in chunks and calls your handlers, without
building a tree. Use it for large documents that you can process in one pass. See
[Streaming Parser](../user-guide/parsing.md#streaming-parser).

## CSS Selectors

CSS selectors are patterns for matching elements:

### Basic Selectors

```rust
// Type selector - matches tag name
soup.find("div")?

// Class selector - matches class attribute
soup.find(".product")?

// ID selector - matches id attribute
soup.find("#header")?

// Universal selector - matches all elements
soup.find("*")?
```

### Attribute Selectors

```rust
// Has attribute
soup.find("[href]")?

// Exact match
soup.find("[type='text']")?

// Contains word
soup.find("[class~='active']")?

// Starts with
soup.find("[href^='https://']")?

// Ends with
soup.find("[src$='.png']")?

// Contains substring
soup.find("[href*='example']")?
```

### Combinators

```rust
// Descendant - any level deep
soup.find("div span")?

// Child - direct children only
soup.find("ul > li")?

// Adjacent sibling - immediately following
soup.find("h1 + p")?

// General sibling - any following sibling
soup.find("h1 ~ p")?
```

### Pseudo-classes

```rust
// First/last child
soup.find("li:first-child")?
soup.find("li:last-child")?

// Nth child
soup.find("li:nth-child(2)")?      // Second child
soup.find("li:nth-child(2n)")?     // Even children
soup.find("li:nth-child(2n+1)")?   // Odd children

// Empty elements
soup.find("div:empty")?

// Negation
soup.find("input:not([type='hidden'])")?
```

### Selector Performance

Different selectors have different performance characteristics:

| Selector | Complexity | Notes |
|----------|------------|-------|
| `#id` | O(1) | Uses ID index |
| `.class` | O(n) | Linear scan with early exit |
| `tag` | O(n) | Linear scan |
| `[attr]` | O(n) | Linear scan |
| `div > span` | O(n) | Depends on tree depth |
| `div span` | O(n²) | Checks all descendants |

Optimization tips:
- Start with ID selector when possible: `#container .item` not `.item`
- Use child combinator (`>`) instead of descendant when appropriate
- Compile selectors for reuse

## Compiled Selectors

For repeated queries, compile the selector once:

```rust
use scrape_core::{Soup, compile_selector};

let selector = compile_selector("div.product")?;

for html in ["<div class='product'>A</div>", "<div class='product'>B</div>"] {
    let soup = Soup::parse(html);
    for product in soup.select_compiled(&selector) {
        println!("{}", product.text());
    }
}
# Ok::<(), scrape_core::QueryError>(())
```

## Element References

Elements are represented by the `Tag` type. A `Tag` borrows from its `Soup`, so the compiler rejects code that
uses it after the document is dropped. `Tag` is `Copy`: it is a reference plus a node ID, not the element data.

## Class and ID Matching

The `class` attribute is split on ASCII whitespace only (space, tab, line feed, form feed, carriage return), as
HTML defines it. A non-breaking space is part of a class name, so `class="a\u{a0}b"` does not match `.a`.
When several elements share an ID, `find("#id")` returns the first in document order and `find_all("#id")`
returns all of them.

## Text Extraction

`tag.text()` returns the text of the element and all its descendants, exactly as parsed: scrape-rs does not
trim or collapse whitespace.

## Error Handling

An invalid selector is an error. A selector that matches nothing is not:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<div>Hello</div>");

assert!(soup.find("div[").is_err());
assert!(soup.find(".missing")?.is_none());
# Ok::<(), scrape_core::QueryError>(())
```

For parse errors, see [Parse Errors](../user-guide/parsing.md#parse-errors).

## Thread Safety

`Soup` is `Send` and `Sync`: you can move a parsed document to another thread or query it from several threads.
A parsed document cannot be modified.

```rust
use scrape_core::Soup;

let soup = Soup::parse("<h1>Title</h1>");

std::thread::scope(|scope| {
    scope.spawn(|| assert!(soup.find("h1").is_ok()));
});
```

To parse many documents at once, use `parse_batch` (`parallel` feature):

```rust,ignore
use scrape_core::parallel::parse_batch;

let soups = parse_batch(&["<p>One</p>", "<p>Two</p>"]);
assert_eq!(soups.len(), 2);
```

## Next Steps

Now that you understand the core concepts:

- Learn about [Parsing](../user-guide/parsing.md) options
- Explore [Querying](../user-guide/querying.md) techniques
