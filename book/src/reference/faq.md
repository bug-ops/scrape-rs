# FAQ and Troubleshooting

Symptoms first, causes second. Each entry links to the chapter that explains the topic in depth.

## My extracted text has no space between words

`<a>Widget</a> <span>$19.99</span>` reads `Widget$19.99`. The parser drops text nodes that consist only of whitespace, and `text` concatenates the rest. Pick the elements separately, join `text_nodes()` (`textNodes` in JavaScript) with a space, or enable `preserve_whitespace`. See [Extracting Text and Attributes](../basics/extracting.md#whitespace).

## `li:nth-child(2)` matches nothing, matches too much, or panics

Counting pseudo-classes (`:nth-child(n)`, `:nth-last-child(n)`, and the `*-of-type` family) are currently unreliable when several siblings are tested in one query. Select the parent and index its `children` instead. See [Selector Support Table](selector-support.md#notes-on-unreliable-selectors).

## `find` returns nothing, but I can see the element in my browser

Check, in this order:

1. **The page is rendered by JavaScript.** scrape-rs parses the HTML it is given; it does not run scripts. Fetch the rendered HTML with a browser tool first.
2. **The parser changed the structure.** Print `soup.to_html()` (`toHtml()`) and look at what the parser built. A `<tr>` outside a `<table>`, for example, is discarded in a normal parse; use [fragment parsing with a context](../intermediate/fragments.md#context-table-rows-and-other-special-elements).
3. **Case.** Class names and IDs are case-sensitive: `.NavBar` does not match `class="navbar"`.
4. **The element is inside `<template>`.** Template contents are not part of the live tree. See [Inside the Document](../advanced/internals.md#template-contents).

## `Soup::parse` returns an empty document

Empty or whitespace-only input yields an empty document. So does Rust's infallible `Soup::parse` when the input nests deeper than 512 levels. Use `Soup::parse_with_config` to see the error. See [Parsing HTML](../basics/parsing.md#when-parsing-can-fail).

## "invalid selector" for a selector that works in my browser

scrape-rs rejects `:has()`, `:is()`, `:where()`, pseudo-elements, state pseudo-classes, and jQuery extensions. Unquoted attribute values must be valid identifiers (`[data-id=7]` needs quotes). The error message position (`line 0, column N`) is only approximate. See [CSS Selector Support](../intermediate/selectors.md#what-is-rejected).

## In Python, `if tag:` skips elements that exist

A `Tag` without child elements is falsy because it defines `__len__`. Compare with `is not None`. See the [Python guide](../bindings/python.md#pythonic-conveniences).

## In WebAssembly, nothing works until I call `init`

Call `await init()` once before creating a `Soup`. Also create a new `SoupConfig` for each `Soup`, because the object is consumed when you pass it in. See the [WebAssembly guide](../bindings/wasm.md).

## `to_html()` output changes between runs

Attributes are stored in a hash map, so their order in serialized HTML and in `attrs` is not guaranteed. Compare parsed data, not serialized strings. Text inside `<script>` and `<style>` is also HTML-escaped when serialized.

## Can I modify the HTML?

Not through `Soup`: documents are read-only. In Rust you can rewrite a stream of HTML with the [streaming parser](../advanced/streaming.md) (`set_attribute`, `remove`, `replace`, and more).

## How do I handle a file that is not UTF-8?

The parser takes `str` input. Decode the bytes first (`std::str::from_utf8` or an encoding crate in Rust, `bytes.decode("latin-1")` in Python, `TextDecoder` in JavaScript). `Soup::from_file` and `Soup.from_file` fail on invalid UTF-8.

## Does the `simd` feature make parsing faster?

No. Since 0.3.0 the feature only exposes standalone byte-scanning helpers. See [Byte-Scanning Helpers](../advanced/simd.md).

## Is a `Soup` thread-safe?

In Rust, `Soup` is `Send + Sync` and immutable, so you can share it across threads. Python and Node.js wrap it in an `Arc`. The WebAssembly build is single-threaded. See [Batch and Parallel Parsing](../advanced/batch.md).

## What does `closest` do with the element itself?

It starts at the parent. `tag.closest("div")` never returns `tag`, even if `tag` is a `div`. This differs from the browser's `Element.closest`.

## Why does `soup.find("p")` on a fragment find elements but `root` is `html`?

A fragment with several top-level nodes is wrapped in a synthetic `<html>` element, which becomes the root. With exactly one top-level element, that element is the root. See [HTML Fragments](../intermediate/fragments.md#what-root-is-for-a-fragment).

## Where are the benchmark numbers?

The repository README publishes results, and the code is in `benches/` and `crates/scrape-core/benches/`. Run `cargo bench -p scrape-core --bench comparison` on your own machine; this book avoids quoting figures that depend on hardware.

## How do I report a bug or ask for a feature?

Open an issue at [github.com/bug-ops/scrape-rs/issues](https://github.com/bug-ops/scrape-rs/issues) with the input HTML, the selector, the language and version, and what you expected. For security issues follow `SECURITY.md` in the repository.

## Where is the API reference?

- Rust: [docs.rs/scrape-core](https://docs.rs/scrape-core)
- Python: the type stubs in the `scrape_rs` package (`__init__.pyi`)
- Node.js: `index.d.ts` in `@fast-scrape/node`
- WebAssembly: `scrape_wasm.d.ts` in `@fast-scrape/wasm`
- The [parity table](../bindings/parity.md) lists every method side by side.
