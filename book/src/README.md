# Introduction

scrape-rs parses HTML and lets you pull data out of it with CSS selectors. The core is written in Rust on top of Servo's `html5ever` parser and `selectors` matching engine, and the same core ships as a Rust crate, a Python package, a Node.js package, a WebAssembly package for browsers, and a command-line tool.

This book takes you from your first query to streaming and batch processing. Each part builds on the previous one, so you can stop as soon as you have what you need.

## What you can do with it

Imagine you want the names and prices from a product page. With scrape-rs that is a few lines in any supported language:

**Rust**

```rust
use scrape_core::Soup;

let html = r#"<ul><li class="product">Widget <b>$19.99</b></li></ul>"#;
let soup = Soup::parse(html);

let prices = soup.select_text("li.product b")?;
assert_eq!(prices, ["$19.99"]);
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
from scrape_rs import Soup

soup = Soup('<ul><li class="product">Widget <b>$19.99</b></li></ul>')
print(soup.select_text("li.product b"))  # ['$19.99']
```

**Node.js**

```javascript
import { Soup } from '@fast-scrape/node';

const soup = new Soup('<ul><li class="product">Widget <b>$19.99</b></li></ul>');
console.log(soup.selectText('li.product b')); // [ '$19.99' ]
```

**Command line**

```bash
echo '<ul><li class="product">Widget <b>$19.99</b></li></ul>' | scrape 'li.product b'
# $19.99
```

## Packages

| Where | Package | Import name |
|-------|---------|-------------|
| Rust | [`scrape-core`](https://crates.io/crates/scrape-core) | `scrape_core` |
| Python 3.11+ | [`fast-scrape`](https://pypi.org/project/fast-scrape) | `scrape_rs` |
| Node.js | [`@fast-scrape/node`](https://www.npmjs.com/package/@fast-scrape/node) | `@fast-scrape/node` |
| Browser and edge runtimes | [`@fast-scrape/wasm`](https://www.npmjs.com/package/@fast-scrape/wasm) | `@fast-scrape/wasm` |
| Command line | [`scrape-cli`](https://crates.io/crates/scrape-cli) | binary `scrape` |

## What to expect

- **Spec-compliant parsing.** Broken HTML is repaired the way a browser repairs it: `<p>a<p>b` becomes two paragraphs inside `<html><head></head><body>`.
- **Read-only documents.** After parsing, you query and extract; you do not edit the tree. Rewriting HTML on the fly is the job of the [streaming parser](advanced/streaming.md).
- **Text or bytes in.** Parse a string, or give the parser [bytes in any encoding](basics/parsing.md#parse-bytes) and let it detect which.
- **Familiar API everywhere, not identical.** The same operations exist in every language, with the casing and return conventions of that language. [API Parity Across Languages](bindings/parity.md) lists every difference.
- **Pre-1.0.** The current release is 0.4.0. Minor releases can contain breaking changes; the [changelog](https://github.com/bug-ops/scrape-rs/blob/main/CHANGELOG.md) lists them. Coming from 0.3? Read [Upgrading from 0.3 to 0.4](migration/upgrading-to-0.4.md).
- **Honest performance claims.** The repository contains benchmarks (`cargo bench -p scrape-core`). Results depend on your hardware and documents, so this book gives guidance on [tuning](advanced/performance.md) instead of speedup numbers.

## How this book is organized

| Part | Goal |
|------|------|
| [Getting Started](getting-started/installation.md) | Install the package, run your first query, learn the vocabulary |
| [Basic Usage](basics/parsing.md) | Parse, select, extract, and navigate |
| [Intermediate](intermediate/selectors.md) | Know exactly which selectors work, reuse them, configure parsing, handle errors |
| [Advanced](advanced/cli.md) | Command line, batch and streaming processing, internals, tuning |
| [Language Guides](bindings/rust.md) | Idioms and differences for Rust, Python, Node.js, and WebAssembly |
| [Migration](migration/overview.md) | Move from scraper, BeautifulSoup, or Cheerio |
| [Reference](reference/feature-flags.md) | Feature flags, CLI options, selector table, FAQ |

## What's Next

Start with [Installation](getting-started/installation.md) to install the package for your language.

## License

scrape-rs is dual-licensed under [Apache-2.0](https://github.com/bug-ops/scrape-rs/blob/main/LICENSE-APACHE) and [MIT](https://github.com/bug-ops/scrape-rs/blob/main/LICENSE-MIT).
