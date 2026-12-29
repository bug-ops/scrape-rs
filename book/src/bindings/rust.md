# Rust

The Rust crate `scrape-core` is the reference implementation: every other language wraps it. This chapter gathers what is particular to Rust, how to structure a scraper, and where each part of the API lives. It assumes you have read the [Basic Usage](../basics/parsing.md) chapters.

## Setup

```toml
[dependencies]
scrape-core = "0.4"                                              # DOM parser and selectors
# scrape-core = { version = "0.4", features = ["parallel"] }     # add features as needed
```

Requirements: Rust 1.100 or later, edition 2024. API reference is on [docs.rs](https://docs.rs/scrape-core).

## The types you meet

| Type | Role |
|------|------|
| `Soup` | A parsed document. Created with `Soup::parse*`, `Soup::from_file`, `Soup::parse_fragment*` |
| `Tag<'a>` | A copyable handle to an element, borrowed from its `Soup` |
| `SoupConfig` | Parsing options, built with `SoupConfig::builder()` |
| `CompiledSelector` | A reusable parsed selector |
| `TextOptions`, `DecodeOptions`, `EncodingReport` | Text joining, and byte input (feature `encoding`) |
| `QueryError`, `ParseError`, `Error` | Failures; see [Error Handling](../intermediate/errors.md) |
| `StreamingSoup` | Callback parser (feature `streaming`) |
| `Document`, `NodeId`, `NodeKind` | Low-level arena access; see [Inside the Document](../advanced/internals.md) |

## Ownership and lifetimes

A `Tag<'a>` borrows the `Soup` that produced it. This is the one place where Rust differs from the other languages: you cannot return a `Tag` from a function that owns the `Soup`. Return owned data instead (`String`, structs) and keep the `Soup` alive while you work with tags.

```rust
use scrape_core::Soup;

#[derive(Debug, PartialEq)]
struct Product {
    name: String,
    price: String,
    url: Option<String>,
}

fn products(html: &str) -> Result<Vec<Product>, scrape_core::QueryError> {
    let soup = Soup::parse(html);
    let mut found = Vec::new();

    for item in soup.find_all("li.product")? {
        let link = item.find("a")?;
        found.push(Product {
            name: link.map(|a| a.text()).unwrap_or_default(),
            price: item.find(".price")?.map(|p| p.text()).unwrap_or_default(),
            url: link.and_then(|a| a.get("href").map(str::to_owned)),
        });
    } // `soup` is dropped here; the owned `Product` values live on

    Ok(found)
}

let result = products(
    r#"<ul><li class="product"><a href="/w">Widget</a><span class="price">$5</span></li></ul>"#,
)?;
assert_eq!(
    result,
    [Product { name: "Widget".into(), price: "$5".into(), url: Some("/w".into()) }]
);
# Ok::<(), scrape_core::QueryError>(())
```

One more lifetime detail: `tag.get("href")` returns an `Option<&str>` that borrows from the `Tag` **value** you call it on, not from the `Soup`. That is fine when the `Tag` sits in a variable, but a closure that takes a `Tag` by value cannot return the `&str`; copy it out first with `.map(str::to_owned)`.

## Result shapes at a glance

| Call | Returns |
|------|---------|
| `soup.find(sel)` | `Result<Option<Tag>, QueryError>` |
| `soup.find_all(sel)` / `select(sel)` | `Result<Vec<Tag>, QueryError>` |
| `soup.select_text(sel)` | `Result<Vec<String>, QueryError>` |
| `soup.select_attr(sel, attr)` | `Result<Vec<Option<String>>, QueryError>` |
| `soup.find_compiled(&sel)` | `Option<Tag>` |
| `tag.get(name)` | `Option<&str>` (borrowed from the document) |
| `tag.text()`, `tag.inner_html()`, `tag.outer_html()` | `String` |
| `tag.children()`, `ancestors()`, `descendants()`, `siblings()` | iterators of `Tag` |
| `Soup::parse(html)` | `Soup` (never fails) |
| `Soup::parse_with_config(html, config)` | `Result<Soup, ParseError>` |

The `Result` layer on queries is only for invalid selectors. Use `?` for it and handle the `Option` for absence.

## Threads

`Soup` is `Send + Sync`, and `CompiledSelector` is too, so both can be shared freely, for example through a `static`:

```rust
use std::sync::LazyLock;

use scrape_core::{CompiledSelector, Soup};

static PRICE: LazyLock<CompiledSelector> =
    LazyLock::new(|| CompiledSelector::compile(".price").expect("a valid selector"));

let soup = Soup::parse("<b class='price'>$5</b>");
assert_eq!(soup.find_compiled(&PRICE).map(|t| t.text()).as_deref(), Some("$5"));
```

A `Tag` borrows its `Soup`, so it can be used on other threads inside `std::thread::scope` while the `Soup` is borrowed.

## Serialization helpers

`Tag` implements the `HtmlSerializer` trait, which offers buffer-based variants for allocation-free output, and `scrape_core::utils` has the escaping functions used by the serializer:

```rust
use scrape_core::{Soup, serialize::HtmlSerializer, utils::{escape_attr, escape_text}};

let soup = Soup::parse("<div><b>x</b></div>");
let div = soup.find("div")?.expect("a div");

let mut buffer = String::with_capacity(64);
div.serialize_inner_into(&mut buffer);
assert_eq!(buffer, "<b>x</b>");

assert_eq!(escape_text("a < b & c"), "a &lt; b &amp; c");
assert_eq!(escape_attr(r#"say "hi""#), "say &quot;hi&quot;");
# Ok::<(), scrape_core::QueryError>(())
```

## Where things live

| Module or item | Contents |
|----------------|----------|
| crate root | `Soup`, `Tag`, `SoupConfig`, `CompiledSelector`, `compile_selector`, `explain`, errors, `Document` types |
| `scrape_core::query` | `find`/`find_all` over a `Document`, `Filter`, `explain`, `Specificity` |
| `scrape_core::serialize` | `HtmlSerializer`, `serialize_node`, `collect_text` |
| `scrape_core::utils` | `escape_text`, `escape_attr`, `is_void_element` |
| `scrape_core::parallel` | Batch parsing (feature `parallel`) |
| `scrape_core::streaming` | Streaming parser (feature `streaming`; also re-exported at the root) |

## Stability

The crate is pre-1.0. `SoupConfig` and the error enums are `#[non_exhaustive]`, which lets future releases add fields and variants without breaking you, as long as you use builders and keep a wildcard arm in `match`. Read the [changelog](https://github.com/bug-ops/scrape-rs/blob/main/CHANGELOG.md) before upgrading across minor versions; for 0.3 users, [Upgrading from 0.3 to 0.4](../migration/upgrading-to-0.4.md) shows what to change.

## What's Next

Python programmers can continue with the [Python guide](python.md); everyone else can jump to the [parity table](parity.md) to see how the other languages differ.
