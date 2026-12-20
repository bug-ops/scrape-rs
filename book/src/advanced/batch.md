# Batch and Parallel Parsing

Parsing one page is fast; parsing ten thousand cached pages is where a single thread becomes the bottleneck. Batch parsing spreads the documents over all CPU cores with one call. This chapter shows the batch functions in Rust, Python, and Node.js, how errors are reported per document, and what to do in the browser, where threads are not available.

## Prerequisites

- [Parsing HTML](../basics/parsing.md) and [Error Handling](../intermediate/errors.md).
- Rust: the `parallel` feature (`scrape-core = { version = "0.3", features = ["parallel"] }`).

## Parse a list of documents

Results come back in the same order as the input.

**Rust**

```rust
use scrape_core::parallel::parse_batch;

let pages = ["<h1>One</h1>", "<h1>Two</h1>", "<h1>Three</h1>"];
let soups = parse_batch(&pages);

let titles: Vec<String> = soups
    .iter()
    .map(|soup| soup.find("h1").ok().flatten().map(|h| h.text()).unwrap_or_default())
    .collect();
assert_eq!(titles, ["One", "Two", "Three"]);
```

**Python**

```python
from scrape_rs import parse_batch

soups = parse_batch(["<h1>One</h1>", "<h1>Two</h1>", "<h1>Three</h1>"])
print([s.find("h1").text for s in soups])  # ['One', 'Two', 'Three']

soups = parse_batch(pages, n_threads=4)  # optional private thread pool of 4
```

**Node.js**

```javascript
import { parseBatch } from '@fast-scrape/node';

const soups = parseBatch(['<h1>One</h1>', '<h1>Two</h1>', '<h1>Three</h1>']);
console.log(soups.map(s => s.find('h1').text)); // [ 'One', 'Two', 'Three' ]

parseBatch(pages, { maxDepth: 64 }); // the optional second argument is a SoupConfig
```

The call blocks until every document is parsed. The returned `Soup` values are ordinary documents that you query as usual.

## Rust: three functions

| Function | Input | Returns | A failing page |
|----------|-------|---------|----------------|
| `parse_batch(&[&str])` | borrowed strings | `Vec<Soup>` | becomes an **empty** document |
| `parse_batch_owned(&[String])` | owned strings | `Vec<Soup>` | becomes an **empty** document |
| `parse_batch_with_config(&[&str], &SoupConfig)` | borrowed strings and a config | `Vec<ParseResult<Soup>>` | an `Err` in that slot |

The first two share the forgiving behavior of `Soup::parse`: a page nested too deeply silently turns into an empty document. When you need to know which pages were rejected, use `parse_batch_with_config`, which reports one result per input:

```rust
use scrape_core::{ParseError, SoupConfig, parallel::parse_batch_with_config};

let config = SoupConfig::builder().max_depth(6).build();
let pages = ["<p>fine</p>", "<div><div><div><div><div><div>too deep</div></div></div></div></div></div>"];

let results = parse_batch_with_config(&pages, &config);

assert!(results[0].is_ok());
assert!(matches!(results[1], Err(ParseError::MaxDepthExceeded { .. })));
```

## Errors in Python, Node.js, and WebAssembly

These bindings return a list of `Soup` and raise one error if any document fails. The message names the first failing index:

```python
try:
    parse_batch(["<p>ok</p>", "<div>" * 600])
except ValueError as error:
    print(error)  # document 1: maximum nesting depth of 512 exceeded
```

To tolerate bad pages, parse them one by one inside your own `try`, or pre-filter the input.

## Control the thread count

| Where | How |
|-------|-----|
| Rust | Rayon's global pool: set the `RAYON_NUM_THREADS` environment variable, or build a pool with `rayon::ThreadPoolBuilder` and call `install` |
| Python | `parse_batch(documents, n_threads=N)` creates a private pool of `N` threads for the call |
| Node.js | Uses Rayon's global pool; set `RAYON_NUM_THREADS` |
| CLI | `scrape -j N` |

## WebAssembly: no threads

The WebAssembly build parses a batch **sequentially**: `parseBatch(documents)` exists for API parity but gains no speed, and it takes no configuration argument. To use several cores in a browser, run one instance per Web Worker and give each worker a slice of the documents.

## Querying in parallel

Parsed documents are immutable, so you can query them from many threads without locks. In Rust a `Soup` is `Send` and `Sync`:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<ul><li>a</li><li>b</li><li>c</li></ul>");

let counts: Vec<usize> = std::thread::scope(|scope| {
    let handles: Vec<_> = ["li", "ul", "p"]
        .into_iter()
        .map(|selector| {
            let soup = &soup;
            scope.spawn(move || soup.find_all(selector).map_or(0, |tags| tags.len()))
        })
        .collect();
    handles.into_iter().map(|h| h.join().expect("thread panicked")).collect()
});

assert_eq!(counts, [3, 1, 0]);
```

## When it helps

Parallel batches pay off with many documents or large ones. For a handful of small pages the cost of coordinating threads can exceed the saving, so measure with your own data ([Performance Tuning](performance.md)). For one huge document, batch parsing does not help; consider the [streaming parser](streaming.md) if you can process it in one pass.

## What's Next

For a single document too large to hold in memory, continue with the [Streaming Parser](streaming.md).
