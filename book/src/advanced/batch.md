# Batch and Parallel Parsing

Parsing one page is fast; parsing ten thousand cached pages is where a single thread becomes the bottleneck. Batch parsing spreads the documents over all CPU cores with one call. This chapter shows the batch functions in Rust, Python, and Node.js, how errors are reported per document, and what to do in the browser, where threads are not available.

## Prerequisites

- [Parsing HTML](../basics/parsing.md) and [Error Handling](../intermediate/errors.md).
- Rust: the `parallel` feature (`scrape-core = { version = "0.4", features = ["parallel"] }`).

## Parse a list of documents

Results come back in the same order as the input.

**Rust**

```rust
use scrape_core::{SoupConfig, parallel::parse_batch_with_config};

let pages = ["<h1>One</h1>", "<h1>Two</h1>", "<h1>Three</h1>"];
let results = parse_batch_with_config(&pages, &SoupConfig::default());

let titles: Vec<String> = results
    .into_iter()
    .filter_map(Result::ok)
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

## Documents as bytes

For downloaded pages, `parse_batch_bytes` decodes and parses in one step. The options apply to the whole batch, but the [encoding is decided](../basics/parsing.md#parse-bytes) for each document on its own. In Rust it is `parallel::parse_batch_bytes(&documents, &options, &config)` with the features `parallel` and `encoding`, and each result carries its `EncodingReport`. In the bindings, `soup.encoding` reports it:

```python
soups = parse_batch_bytes(bodies, "windows-1251", n_threads=4)  # also: fallback=..., config=...
```

```javascript
const soups = parseBatchBytes(bodies, { encoding: 'windows-1251' }, { maxDepth: 64 });
```

## Node.js: without blocking the event loop

`parseBatch` is synchronous. In a server, use the promise-based forms, each of which accepts an optional `AbortSignal`: `parseBatchAsync(documents, config?, signal?)`, `Soup.parseAsync(html, config?, signal?)`, and `Soup.fromFileAsync(path, config?, signal?)`.

```javascript
import { parseBatchAsync } from '@fast-scrape/node';

const controller = new AbortController();
const pending = parseBatchAsync(pages, undefined, controller.signal);
controller.abort(); // rejects only if the work is still queued
const soups = await pending.catch(error => {
  if (error.name !== 'AbortError') throw error;
  return [];
});
```

A signal cancels only work that is still queued: that promise rejects with an `AbortError`. A parse that has started runs to completion and the promise resolves, even though the signal is aborted. `AbortSignal.timeout` therefore does not limit how long parsing takes. A wrong argument type throws synchronously, while parse and file errors reject.

## Rust: one result per document

`parse_batch_with_config(&[&str], &SoupConfig)` returns a `Vec<ParseResult<Soup>>` with one entry per input, so a failing page does not affect the others:

```rust
use scrape_core::{ParseError, SoupConfig, parallel::parse_batch_with_config};

let config = SoupConfig::builder().max_depth(6).build();
let pages = ["<p>fine</p>", "<div><div><div><div><div><div>too deep</div></div></div></div></div></div>"];

let results = parse_batch_with_config(&pages, &config);

assert!(results[0].is_ok());
assert!(matches!(results[1], Err(ParseError::MaxDepthExceeded { .. })));
```

## Errors in Python, Node.js, and WebAssembly

The bindings take the same configuration as the constructor (`config=` in Python, a second argument in JavaScript). They return a list of `Soup` and raise one error if any document fails. The message names the first failing index:

```python
try:
    parse_batch(["<p>ok</p>", "<div>" * 600])
except ValueError as error:
    print(error)  # document 1: maximum nesting depth of 512 exceeded at line 1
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

The WebAssembly build parses a batch **sequentially**: `parseBatch(documents, config?)` exists for API parity but gains no speed. To use several cores in a browser, run one instance per Web Worker and give each worker a slice of the documents.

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
