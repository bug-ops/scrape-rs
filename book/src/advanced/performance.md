# Performance Tuning

scrape-rs is fast by default, so most programs need no tuning. When yours does, the advice here is ordered from the biggest wins to the smallest, and each tip says what to measure.

This chapter deliberately contains no speedup numbers. They depend on your documents, selectors, and hardware. The repository ships its own benchmark suite, so measure on your data:

```bash
cargo bench -p scrape-core                       # all benchmarks
cargo bench -p scrape-core --bench comparison    # against other libraries
```

## Prerequisites

- [Selecting Elements](../basics/selecting.md) and [Compiled Selectors](../intermediate/compiled-selectors.md).

## 1. Parse each document once

Parsing is the most expensive step, and a `Soup` can be queried any number of times. Keep the `Soup` and ask it several questions rather than re-parsing the same text:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<h1>Title</h1><a href='/a'>A</a><a href='/b'>B</a>");

let title = soup.select_text("h1")?;
let links = soup.select_attr("a", "href")?;
assert_eq!(title, ["Title"]);
assert_eq!(links.len(), 2);
# Ok::<(), scrape_core::Error>(())
```

## 2. Use all cores for many documents

With many documents, `parse_batch` runs on every core. See [Batch and Parallel Parsing](batch.md). In Python and Node.js it is a single call; in WebAssembly it is sequential, so use Web Workers.

## 3. Do not build a tree you do not need

If you only extract data in one forward pass over a huge document, or rewrite HTML, the [streaming parser](streaming.md) avoids the tree entirely. It supports a smaller selector language.

## 4. Narrow the work

- **Start from a container.** `container.find_all("a")` examines only that element's subtree, so it does less than `soup.find_all("a")`.
- **Ask for what you need.** `select_text` and `select_attr` read values directly. Calling `text()` on the root of a large document builds one big string you probably do not need.
- **Stop early.** Use `find` (first match) rather than `find_all` followed by taking the first element.
- **Be specific.** `ul.products > li` has fewer candidates than `li`, and the universal selector `*` has the most. `explain` flags it:

```rust
use scrape_core::explain;

let report = explain("*")?;
assert!(!report.hints.is_empty());
# Ok::<(), scrape_core::QueryError>(())
```

## 5. Bare `#id` and `.class` selectors are indexed

When a document is finished, an index of IDs and classes is built. A document-wide query that is **exactly** `#name` or `.name` (nothing else in the selector), as a string or a compiled selector, is answered from the index without matching the tree. A query on a `Tag` walks its subtree. Compound selectors such as `div.name` or `#a .b` go through the general matcher, which is still fast. If one class uniquely identifies your target, `.name` alone is the cheapest form.

## 6. Compile selectors you reuse

When the same selector runs against thousands of documents, parse it once with a [compiled selector](../intermediate/compiled-selectors.md). The saving is the selector parsing cost, so it matters most for short documents and many queries.

## 7. Reuse buffers for text (Rust)

`Tag::text()` allocates a new `String`. Inside a hot loop, `text_into` appends to a buffer you clear and reuse:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<p>one</p><p>two</p><p>three</p>");
let mut buffer = String::new();
let mut longest = 0;

for p in soup.find_all("p")? {
    buffer.clear();
    p.text_into(&mut buffer);
    longest = longest.max(buffer.len());
}
assert_eq!(longest, 5);
# Ok::<(), scrape_core::Error>(())
```

## 8. Leave the defaults alone unless you have a reason

| Setting | Effect on cost |
|---------|----------------|
| `preserve_whitespace = true` | Keeps whitespace-only text nodes: more nodes, more memory |
| `include_comments = true` | Keeps comment nodes: more nodes |
| lower `max_depth` | Rejects pathological documents earlier |

## 9. Know the costly selectors

Within one query, combinators, counting pseudo-classes such as `:nth-of-type()`, `:has()` and `of S` cost time in proportion to the number of elements, also together. `:-scrape-contains()` grows with nodes times depth. A `Tag` method starts over on each call, so calling `Tag::find*`, `select*`, `matches` or `closest` once per element of a long list of siblings takes quadratic time with `+`, `~`, `:has()` or `:nth-child()`: prefer one query over the whole document. See [CSS Selector Support](../intermediate/selectors.md#relational-and-logical-pseudo-classes).

## 10. Build and ship for speed

- Build Rust in `--release`; debug builds are many times slower.
- Debug builds that run `:nth-*` selectors over long sibling lists can take quadratic time, because with debug assertions on the `selectors` crate recounts positions without its cache. A profile override in a dependency does not reach your build, so add this to your workspace `Cargo.toml` if that hurts:
  ```toml
  [profile.dev.package.selectors]
  debug-assertions = false
  ```
- For WebAssembly, measure the end-to-end cost of calling across the JavaScript boundary: many tiny calls (one `find` per element) cost more than a few bigger ones (`selectText`, `findAll`).

## Measure, then decide

A quick wall-clock check is often enough:

```rust
use std::time::Instant;

use scrape_core::Soup;

let html = "<ul>".to_string() + &"<li class='x'>item</li>".repeat(10_000) + "</ul>";

let start = Instant::now();
let soup = Soup::parse(&html);
let parse_time = start.elapsed();

let start = Instant::now();
let count = soup.find_all("li.x")?.len();
let query_time = start.elapsed();

assert_eq!(count, 10_000);
println!("parse: {parse_time:?}, query: {query_time:?}");
# Ok::<(), scrape_core::Error>(())
```

For stable numbers use `cargo bench` (Criterion) in the repository.

## What's Next

You have seen every capability of the library. The [Language Guides](../bindings/rust.md) collect the idioms and quirks of each language in one place.
