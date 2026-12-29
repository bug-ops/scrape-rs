# Compiled Selectors

Every call to `find("div.item > span")` first parses the selector text, then matches it. If you run the same selector against hundreds of pages, that parsing repeats hundreds of times. A compiled selector parses once and can be reused against any number of documents. This chapter shows how to compile, reuse, and (in Rust) analyze selectors.

## Prerequisites

- [CSS Selector Support](selectors.md).

## Compile once, use many times

**Rust**

```rust
use scrape_core::{CompiledSelector, Soup};

let price = CompiledSelector::compile("li.product > .price")?;

let pages = [
    "<ul><li class='product'><span class='price'>$5</span></li></ul>",
    "<ul><li class='product'><span class='price'>$7</span></li></ul>",
];

for html in pages {
    let soup = Soup::parse(html);
    let found = soup.find_compiled(&price).expect("a price on every page");
    println!("{}", found.text());
}
assert_eq!(price.source(), "li.product > .price");
# Ok::<(), scrape_core::QueryError>(())
```

`scrape_core::compile_selector(sel)` is a function form of `CompiledSelector::compile(sel)`.

**Python**

```python
from scrape_rs import Soup, compile_selector

price = compile_selector("li.product > .price")

for html in pages:
    soup = Soup(html)
    print(soup.find_compiled(price).text)
```

**Node.js and WebAssembly**

```javascript
import { Soup, CompiledSelector } from '@fast-scrape/node'; // or '@fast-scrape/wasm'

const price = CompiledSelector.compile('li.product > .price');

for (const html of pages) {
  const soup = new Soup(html);
  console.log(soup.findCompiled(price).text);
}
```

In JavaScript, compiling is a static method, `CompiledSelector.compile`. Python has the free function `compile_selector`.

## The compiled query methods

Compiled selectors have their own query methods, on both `Soup` and `Tag`:

| Task | Rust | Python | Node.js / WebAssembly |
|------|------|--------|-----------------------|
| First match | `find_compiled(&sel)` | `find_compiled(sel)` | `findCompiled(sel)` |
| All matches | `select_compiled(&sel)` | `select_compiled(sel)` | `selectCompiled(sel)` |
| Test one element (`Tag` only) | `matches_compiled(&sel)` | `matches_compiled(sel)` | `matchesCompiled(sel)` |

Testing one element counts its siblings afresh on every call. With `:nth-child` and other counting pseudo-classes, do not filter a long list this way: one `select_compiled` query does the counting once.

Because the selector is already valid, these methods cannot fail with a selector error. In Rust they return `Option<Tag>` and `Vec<Tag>` directly, without `Result`:

```rust
use scrape_core::{CompiledSelector, Soup};

let items = CompiledSelector::compile("li")?;
let soup = Soup::parse("<ul><li>A</li><li>B</li></ul>");

let all = soup.select_compiled(&items);
assert_eq!(all.len(), 2);

let ul = soup.find("ul")?.expect("a list");
assert_eq!(ul.select_compiled(&items).len(), 2); // scoped, like find_all
# Ok::<(), scrape_core::QueryError>(())
```

A compiled selector is an ordinary value: clone it, store it in a struct, or build it in a `static` through `std::sync::LazyLock` so that it is parsed on first use only.

## When it matters

Compiling removes selector parsing from the loop; it does not change how matching works. A document-wide query for a bare `#id` or `.class` is answered from the index, compiled or not. The saving is largest when the selector is complex and documents are small. For a single query on a large page, parsing the selector is a negligible share of the time and `find` is just as good. Measure before you restructure code for it ([Performance Tuning](../advanced/performance.md)).

Compile errors surface early, which is a benefit of its own: a typo in a selector fails at start-up instead of in the middle of a crawl.

```rust
use scrape_core::{CompiledSelector, QueryError};

let err = CompiledSelector::compile("li::before").unwrap_err();
assert!(matches!(err, QueryError::InvalidSelector { .. }));
```

## Ask whether a selector needs the tree (Rust)

`depends_on_tree()` is `true` when matching looks beyond an element's own name and attributes: a combinator, or a pseudo-class such as `:first-child` or `:has()`, at any level. When it is `false`, a start tag alone decides the match, which is the rule `scrape --stream` applies.

```rust
use scrape_core::CompiledSelector;

assert!(!CompiledSelector::compile("a[href]:not(.local)")?.depends_on_tree());
assert!(CompiledSelector::compile("ul > li")?.depends_on_tree());
# Ok::<(), scrape_core::QueryError>(())
```

## Explain a selector (Rust and CLI)

`explain` analyzes a selector without running it. It reports specificity (the CSS rule that decides which style wins) and performance hints.

```rust
use scrape_core::{Soup, explain_with_document};

let soup = Soup::parse("<div class='content'><p>a</p><p>b</p></div>");

let report = explain_with_document("div.content > p", soup.document())?;
assert_eq!(report.specificity.to_string(), "(0, 1, 2)");
assert_eq!(report.estimated_matches, Some(2));
println!("{}", report.format());
# Ok::<(), scrape_core::QueryError>(())
```

Output:

```text
Selector: div.content > p
Specificity: (0, 1, 2)
Description: Elements matching a child selector
Estimated matches: 2
```

`explain(selector)` is the same without a document, so `estimated_matches` is `None`. The hints cover only a few patterns: the universal selector (`*`), the descendant combinator, and lone ID or class selectors.

The same report is available from the command line:

```bash
scrape --explain 'div.content > p'
```

> **Note.** For a selector list, `explain` reports the specificity of its most specific selector.

## What's Next

Parsing itself can be tuned too. [Configuration](configuration.md) covers parse limits, strict mode, whitespace, and comments.
