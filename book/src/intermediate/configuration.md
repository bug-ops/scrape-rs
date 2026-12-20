# Configuration

Defaults suit most pages, but four settings change how a document is built: how deep it may nest, whether malformed input is rejected, whether whitespace-only text is kept, and whether comments are kept. This chapter explains each, with the effect you can observe.

## Prerequisites

- [Parsing HTML](../basics/parsing.md).

## The four settings

| Setting | Rust field | Python | Node.js / WebAssembly | Default |
|---------|-----------|--------|-----------------------|---------|
| Maximum nesting depth | `max_depth` | `max_depth` | `maxDepth` | `512` |
| Reject malformed input | `strict_mode` | `strict_mode` | `strictMode` | `false` |
| Keep whitespace-only text | `preserve_whitespace` | `preserve_whitespace` | `preserveWhitespace` | `false` |
| Keep comments | `include_comments` | `include_comments` | `includeComments` | `false` |

## Passing a configuration

**Rust** builds a `SoupConfig` with a builder, then calls `parse_with_config`, which returns a `Result`:

```rust
use scrape_core::{Soup, SoupConfig};

let config = SoupConfig::builder()
    .max_depth(64)
    .preserve_whitespace(true)
    .include_comments(true)
    .build();

let soup = Soup::parse_with_config("<p>kept</p>", config)?;
assert!(soup.find("p")?.is_some());
# Ok::<(), scrape_core::Error>(())
```

`SoupConfig` is `#[non_exhaustive]`, so you cannot write it as a struct literal outside the crate. Start from `SoupConfig::default()` and assign fields, or use the builder; both work.

**Python** takes keyword arguments:

```python
from scrape_rs import Soup, SoupConfig

config = SoupConfig(max_depth=64, preserve_whitespace=True, include_comments=True)
soup = Soup("<p>kept</p>", config)
```

**Node.js** takes a plain object; every field is optional and unknown keys are ignored:

```javascript
const soup = new Soup('<p>kept</p>', { maxDepth: 64, preserveWhitespace: true, includeComments: true });
```

**WebAssembly** takes a `SoupConfig` object that you fill in with setters:

```javascript
import init, { Soup, SoupConfig } from '@fast-scrape/wasm';

await init();
const config = new SoupConfig();
config.maxDepth = 64;
config.preserveWhitespace = true;
const soup = new Soup('<p>kept</p>', config);
```

> **Note.** A WebAssembly `SoupConfig` is handed to Rust by value, which consumes the JavaScript object. Create a new `SoupConfig` for each `Soup` instead of reusing one.

## `max_depth`: guard against hostile nesting

A document nested deeper than `max_depth` is rejected instead of consuming unbounded memory:

```rust
use scrape_core::{ParseError, Soup, SoupConfig};

let config = SoupConfig::builder().max_depth(2).build();
let result = Soup::parse_with_config("<div><div>deep</div></div>", config);

assert!(matches!(result, Err(ParseError::MaxDepthExceeded { max_depth: 2, .. })));
```

The error message is `maximum nesting depth of 2 exceeded`. Real pages rarely nest beyond a few dozen levels, so the default of 512 is generous; lower it when parsing untrusted input. Fragment parsing uses the same limit.

## `strict_mode`: reject malformed input

In strict mode the parser fails on the first parse error where it would normally recover. That includes a missing `<!DOCTYPE html>`, so a bare `<p>x</p>` is already malformed:

```rust
use scrape_core::{ParseError, Soup, SoupConfig};

let strict = || SoupConfig::builder().strict_mode(true).build();

let bare = Soup::parse_with_config("<p>x</p>", strict());
assert!(matches!(bare, Err(ParseError::MalformedHtml { .. })));

let proper = "<!DOCTYPE html><html><head><title>t</title></head><body><p>x</p></body></html>";
assert!(Soup::parse_with_config(proper, strict()).is_ok());

let stray = Soup::parse_with_config("<!DOCTYPE html><title>t</title><p>x</p></b>", strict());
assert!(matches!(stray, Err(ParseError::MalformedHtml { .. })));
```

Use strict mode to validate generated HTML, not to scrape the open web, where nearly every page has at least one error. The message names the first problem, for example `malformed HTML: Unexpected token`. The error does not carry a source position today.

## `preserve_whitespace`: keep whitespace-only text

By default the text between `</a>` and `<span>` in `<a>Widget</a> <span>$19.99</span>` is discarded. Turn the option on to keep it:

```rust
use scrape_core::{Soup, SoupConfig};

let html = "<li><a>Widget</a> <span>$19.99</span></li>";

let default = Soup::parse(html);
assert_eq!(default.find("li")?.expect("li").text(), "Widget$19.99");

let config = SoupConfig::builder().preserve_whitespace(true).build();
let kept = Soup::parse_with_config(html, config)?;
assert_eq!(kept.find("li")?.expect("li").text(), "Widget $19.99");
# Ok::<(), scrape_core::Error>(())
```

Expect more nodes, and text with newlines and indentation, on pretty-printed pages. Combine with the whitespace-normalizing snippet from [Extracting Text and Attributes](../basics/extracting.md#whitespace).

## `include_comments`: keep comments

Comments are removed by default. With `include_comments` they stay in the tree and appear in serialized output. They are still not elements, so selectors and `text` ignore them:

```rust
use scrape_core::{Soup, SoupConfig};

let html = "<div><!-- note --><b>x</b></div>";

let plain = Soup::parse(html);
assert!(!plain.to_html().contains("note"));

let config = SoupConfig::builder().include_comments(true).build();
let kept = Soup::parse_with_config(html, config)?;
assert!(kept.to_html().contains("<!-- note -->"));
assert_eq!(kept.find("div")?.expect("div").text(), "x");
# Ok::<(), scrape_core::Error>(())
```

## Batches and fragments

Rust's `parse_fragment_with_config` and `parse_batch_with_config` take the same `SoupConfig`; see [HTML Fragments](fragments.md) and [Batch and Parallel Parsing](../advanced/batch.md). In Python, `parse_batch` has no `config` argument, and neither has WebAssembly's `parseBatch`; Node.js's `parseBatch(documents, config)` does.

## What's Next

Things go wrong in a few well-defined ways. [Error Handling](errors.md) maps every failure to its type in each language.
