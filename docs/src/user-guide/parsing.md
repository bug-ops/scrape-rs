# Parsing HTML

This chapter covers different ways to parse HTML documents with scrape-rs.

## Basic Parsing

The simplest way to parse HTML is with `Soup::parse()`:

```rust
use scrape_core::Soup;

let html = "<html><body><h1>Hello</h1></body></html>";
let soup = Soup::parse(html);
```

This uses default configuration and is suitable for most use cases.

## Parsing Configuration

`Soup::parse` never fails. To set limits or to see why a document was rejected, use `SoupConfig` with
`Soup::parse_with_config`, which returns a `Result`:

```rust
use scrape_core::{Soup, SoupConfig};

let config = SoupConfig::builder()
    .max_depth(256)
    .preserve_whitespace(true)
    .include_comments(true)
    .build();

let soup = Soup::parse_with_config("<div><p>Hello</p></div>", config)?;
assert!(soup.find("p")?.is_some());
# Ok::<(), Box<dyn std::error::Error>>(())
```

### Configuration Options

| Option | Default | Effect |
|--------|---------|--------|
| `max_depth` | 512 | Parsing fails when elements nest deeper than this |
| `strict_mode` | `false` | Parsing fails on malformed HTML |
| `preserve_whitespace` | `false` | Keeps whitespace-only text nodes |
| `include_comments` | `false` | Keeps comment nodes |

### Parse Errors

Empty or whitespace-only input gives an empty document. A document that exceeds `max_depth` is an error
whether or not strict mode is on:

```rust
use scrape_core::{ParseError, Soup, SoupConfig};

let config = SoupConfig::builder().max_depth(2).build();
let error = Soup::parse_with_config("<div><div><div></div></div></div>", config).unwrap_err();

assert!(matches!(error, ParseError::MaxDepthExceeded { max_depth: 2, .. }));
```

`Soup::parse`, `parse_fragment`, and `parse_fragment_with_context` return an empty document instead of an
error. In the Python, Node.js, and WASM bindings the constructor raises.

## Fragment Parsing

Parse HTML fragments without wrapping in `<html><body>`:

```rust
use scrape_core::Soup;

let soup = Soup::parse_fragment("<span>A</span><span>B</span>");
```

Fragment parsing:
- Does not add `<html>` or `<body>` wrappers
- Parses as if content appeared inside `<body>`
- Useful for processing snippets

### Context Element

Specify parsing context for special elements:

```rust
use scrape_core::Soup;

// Parse table rows without <table> wrapper
let soup = Soup::parse_fragment_with_context("<tr><td>Data</td></tr>", "tbody");
```

Common contexts:
- `"body"` (default): Standard HTML elements
- `"table"`: Allows `<tr>` without `<tbody>`
- `"tbody"`: Allows `<tr>` directly
- `"tr"`: Allows `<td>` directly
- `"select"`: Allows `<option>` directly

## Parsing from File

```rust,no_run
use std::path::Path;

use scrape_core::Soup;

let soup = Soup::from_file(Path::new("index.html"))?;
# Ok::<(), scrape_core::Error>(())
```

## Parser Modes

### DOM Parser (Default)

`Soup` builds the complete document tree in memory. Memory use grows with the document, and you can query it
any number of times and navigate between elements.

### Streaming Parser

`StreamingSoup` (Rust only, `streaming` feature) reads HTML in chunks and calls your handlers as elements
arrive, without building a tree. It does not keep the whole document, but its memory use is not constant.
It grows in two cases, and neither has a limit:

- **Element nesting depth**: the parser tracks every element that is still open, so deeply nested or never
  closed tags keep adding to memory.
- **Unterminated tokens**: a tag or comment split across chunks is buffered whole until it ends.

Such input can take many times its own size in memory, so cap the input size when you stream untrusted HTML.

A selector can match across chunk boundaries:

```rust
use scrape_core::StreamingSoup;

let mut streaming = StreamingSoup::new();
streaming.on_element("a[href]", |el| {
    println!("Link: {:?}", el.get_attribute("href"));
    Ok(())
})?;

let mut processor = streaming.start();
processor.write(b"<a hr")?;
processor.write(b"ef='/docs'>Docs</a>")?;
let finished = processor.end()?;

assert_eq!(finished.stats().elements_count, 1);
# Ok::<(), scrape_core::Error>(())
```

Output:

```text
Link: Some("/docs")
```

- `on_element`, `on_text`, and `on_end_tag` return an error for an empty or unsupported selector.
- One text node can reach an `on_text` handler in several pieces.
- An error returned by a handler comes back unchanged from `write` or `end`. After any error, the processor
  rejects further calls.

`start` discards the rewritten HTML. To modify HTML as it streams, pass a sink to `start_with_output`:

```rust
use std::sync::mpsc;

use scrape_core::StreamingSoup;

let (sender, receiver) = mpsc::channel();
let mut streaming = StreamingSoup::new();
streaming.on_element("a", |el| el.set_attribute("rel", "noopener"))?;

let mut processor = streaming.start_with_output(move |bytes| {
    let _ = sender.send(bytes.to_vec());
});
processor.write(b"<a>Link</a>")?;
processor.end()?;

let output: Vec<u8> = receiver.iter().flatten().collect();
assert_eq!(output, b"<a rel=\"noopener\">Link</a>");
# Ok::<(), scrape_core::Error>(())
```

## Encoding

scrape-rs expects UTF-8 input. If your HTML uses a different encoding, convert it first, for example with the
[`encoding_rs`](https://crates.io/crates/encoding_rs) crate.

## Malformed HTML

By default scrape-rs recovers from malformed HTML the way browsers do: it closes unclosed tags, restructures
misnested ones, and keeps going.

### Strict Mode

Turn on strict mode to reject such input instead:

```rust
use scrape_core::{Soup, SoupConfig};

let config = SoupConfig::builder().strict_mode(true).build();

match Soup::parse_with_config("<div></span></div>", config) {
    Ok(_) => println!("Parsed"),
    Err(error) => println!("Rejected: {error}"),
}
```

Strict mode reports the first error only. It applies to what the HTML5 specification counts as a parse error,
so a full document without `<!DOCTYPE html>` is also rejected.

## Next Steps

- Learn about [Querying](querying.md) elements
