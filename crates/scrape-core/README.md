# scrape-core

[![Crates.io](https://img.shields.io/crates/v/scrape-core)](https://crates.io/crates/scrape-core)
[![docs.rs](https://img.shields.io/docsrs/scrape-core)](https://docs.rs/scrape-core)
[![MSRV](https://img.shields.io/badge/MSRV-1.100-blue)](https://github.com/bug-ops/scrape-rs)
[![License](https://img.shields.io/crates/l/scrape-core)](../../LICENSE-MIT)

High-performance HTML parsing library core. Pure Rust implementation with no FFI dependencies.

## Installation

```toml
[dependencies]
scrape-core = "0.4"
```

Or with cargo:

```bash
cargo add scrape-core
```

> [!IMPORTANT]
> Requires Rust 1.100 or later.

## Usage

```rust
use scrape_core::Soup;

let html = r#"
    <html>
        <body>
            <div class="content">Hello, World!</div>
            <div class="content">Another div</div>
        </body>
    </html>
"#;

let soup = Soup::parse(html);

// Find first element by tag
if let Ok(Some(div)) = soup.find("div") {
    println!("Text: {}", div.text());
}

// CSS selectors
for el in soup.select("div.content").unwrap() {
    println!("{}", el.inner_html());
}
```

## Parse errors

`Soup::parse` never fails: it returns an empty document when parsing fails. To see the error, use
`Soup::parse_with_config`, which fails when the input nests deeper than `max_depth`, has a tag with more
than `max_attributes` attributes or needs more than `max_extra_nodes` extra nodes, and, in strict mode, on
malformed HTML, which includes a full document without `<!DOCTYPE html>`.

```rust
use scrape_core::{Soup, SoupConfig};

let config = SoupConfig::builder().strict_mode(true).build();
assert!(Soup::parse_with_config("<div></span></div>", config).is_err());
```

`Soup` is `Send` and `Sync`.

## Selectors and text

Besides the CSS basics, selectors support `:has()`, `:is()`, `:where()`, `:nth-child(n of S)`, form states such as
`:checked` and `:disabled`, `:lang()`, and the extension `:-scrape-contains("text")`. `text_with` joins text with a
separator and optional stripping:

```rust
use scrape_core::{Soup, TextOptions};

let soup = Soup::parse("<ul><li> <a href=/a>A</a> </li><li>B</li></ul>");
assert_eq!(soup.find_all("li:has(a)").unwrap().len(), 1);
assert_eq!(soup.text_with(&TextOptions::new().separator("|").strip(true)), "A|B");
```

The time a selector with `:has()` takes can grow faster than quadratically with the number of elements, above all with
sibling combinators inside it.

## Debug builds

With debug assertions on, the `selectors` crate recounts sibling positions without its cache, so `:nth-*` selectors take
quadratic time on long lists of siblings. Release builds are not affected. A profile override in a dependency does not
apply to the crates that use it, so add this to your workspace `Cargo.toml` if debug builds are too slow:

```toml
[profile.dev.package.selectors]
debug-assertions = false
```

## Features

Enable optional features in `Cargo.toml`:

```toml
[dependencies]
scrape-core = { version = "0.4", features = ["encoding", "parallel"] }
```

| Feature | Description | Default |
|---------|-------------|---------|
| `encoding` | `Soup::parse_bytes`: parsing of bytes in any encoding of the WHATWG Encoding Standard | No |
| `parallel` | Parallel batch processing via Rayon | No |
| `streaming` | Streaming parser via lol_html, processes HTML in chunks without building a DOM | No |
| `xml` | `Soup::parse_xml`: feeds, sitemaps and other XML, with names kept as written | No |
| `full` | Enable all features | No |

> [!TIP]
> Start with default features for fastest compile times. Add `encoding`, `parallel`, `streaming`, or `xml` when you need them.

## Performance

Performance improvements across all metrics:

| Metric | Result | vs Competitors |
|--------|--------|----------------|
| **Parse 1KB** | 11 µs | 20-38x faster |
| **Parse 100KB** | 2.96 ms | 9.5-22x faster |
| **Parse 1MB** | 15.5 ms | 66-135x faster |
| **Query (by class)** | 20 ns | 40,000x faster |
| **Memory (100MB doc)** | 145 MB | 14-22x smaller |

**Architecture optimizations:**
- **Selector fast-paths** — Direct optimization for tag-only, class-only, ID-only patterns
- **Arena-based DOM allocation** — Cache-friendly, zero per-node heap allocations
- **50-70% memory reduction** — Zero-copy serialization via Cow<str>
- **Parallel batch processing** — Rayon-powered when `parallel` feature is enabled

See full comparative benchmarks in the [main project README](https://github.com/bug-ops/scrape-rs#performance) comparing against BeautifulSoup4, lxml, Cheerio, and other Rust parsers.

## Type Safety

Compile-time safety via the **typestate pattern**:

- **Document lifecycle states** — Building (construction) → Queryable (ready) → Sealed (immutable)
- **Sealed traits** — Prevent unintended implementations while allowing future extensions
- **Zero runtime overhead** — State encoding uses PhantomData with no allocation cost
- **Trait abstractions** — HtmlSerializer trait and ElementFilter iterators for consistent DOM access

All safety guarantees are verified at compile time with zero performance impact.

## Architecture

```text
scrape-core/
├── dom/       # Arena-based DOM representation
├── parser/    # html5ever integration
├── query/     # CSS selector engine
├── encoding/  # Encoding detection and decoding
├── streaming/ # lol_html-based streaming parser
└── parallel/  # Rayon-based parallelization
```

### Built on Servo and Cloudflare

**Parsing & Selection (Servo browser engine):**
- [html5ever](https://crates.io/crates/html5ever) — Spec-compliant HTML5 parser
- [selectors](https://crates.io/crates/selectors) — CSS selector matching engine
- [cssparser](https://crates.io/crates/cssparser) — CSS parser
- [markup5ever](https://crates.io/crates/markup5ever) — Common HTML/XML tree data structures

**Streaming Parser (Cloudflare):**
- [lol_html](https://github.com/cloudflare/lol_html) — High-performance streaming HTML parser with an event-driven API

## Documentation

- [User guide](https://bug-ops.github.io/scrape-rs/)
- [Upgrading from 0.3 to 0.4](https://bug-ops.github.io/scrape-rs/migration/upgrading-to-0.4.html)

## MSRV policy

Minimum Supported Rust Version: **1.100**. MSRV increases are minor version bumps.

## Related packages

This crate is part of [fast-scrape](https://github.com/bug-ops/scrape-rs):

| Platform | Package |
|----------|---------|
| Python | [`fast-scrape`](https://pypi.org/project/fast-scrape) |
| Node.js | [`@fast-scrape/node`](https://www.npmjs.com/package/@fast-scrape/node) |
| WASM | [`@fast-scrape/wasm`](https://www.npmjs.com/package/@fast-scrape/wasm) |

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or [MIT License](../../LICENSE-MIT) at your option.
