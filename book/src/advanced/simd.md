# Byte-Scanning Helpers (SIMD)

The `simd` feature has a promising name and a modest job. This chapter tells you precisely what it provides, so you neither expect speedups it does not deliver nor miss a utility you could use.

## What the `simd` feature is

Enabling `simd` exposes the `scrape_core::simd` module: a set of standalone functions for scanning raw bytes and class attributes. They are built on the [`memchr`](https://crates.io/crates/memchr) crate, which picks a vectorized implementation (SSE2, AVX2, NEON, or WebAssembly SIMD) on its own, and on scalar loops for class handling.

What it does **not** do:

- It does **not** make `Soup::parse` or selector queries faster. The parser and the query engine do not depend on this module.
- It does **not** select hardware paths in scrape-rs itself. Earlier releases described hardware dispatch; since 0.3.0 the documentation says only what the code does.
- It has no effect on the CLI, and there is no WebAssembly `hasSimdSupport()` anymore (removed in 0.3.0).

The Python and Node.js packages are built with the feature on, but there is nothing to call from those languages.

You need the feature only when your own Rust code scans bytes or class lists and wants ready-made, allocation-free helpers.

```toml
[dependencies]
scrape-core = { version = "0.3", features = ["simd"] }
```

## Find markers in raw bytes

```rust
use scrape_core::simd::{find_tag_end, find_tag_start, scan_until_any};

let html = b"Hello <span class=\"x\">World</span>";

assert_eq!(find_tag_start(html), Some(6));          // first '<'
assert_eq!(find_tag_end(html), Some(21));           // first '>'
assert_eq!(scan_until_any(html, b" <"), Some(5));   // first space or '<'
assert_eq!(find_tag_start(b"plain text"), None);
```

`find_close_tag`, `find_self_close`, and `find_attr_delimiter` follow the same pattern for `</`, `/>`, and attribute delimiters.

## Search for text

```rust
use scrape_core::simd::{TextFinder, contains_text, count_text, find_text};

let page = b"price: 5, price: 7, cost: 9";

assert_eq!(find_text(page, b"price"), Some(0));
assert_eq!(count_text(page, b"price"), 2);
assert!(contains_text(page, b"cost"));

// Reuse one needle across many haystacks
let finder = TextFinder::new(b"price");
assert!(finder.contains(page));
assert_eq!(finder.count(b"no match here"), 0);
```

## Work with class lists

`contains_class` checks for a whole class token without allocating. It splits on ASCII whitespace and compares exact tokens:

```rust
use scrape_core::simd::{contains_class, split_classes};

let classes = "container  flex-row\tjustify-center";

assert!(contains_class(classes, "flex-row"));
assert!(!contains_class(classes, "flex")); // a prefix is not a match
assert!(!contains_class(classes, ""));     // an empty target never matches

let all: Vec<&str> = split_classes(classes).collect();
assert_eq!(all, ["container", "flex-row", "justify-center"]);
```

## Diagnostics

`scrape_core::simd::simd_impl()` returns a short label for the build target, such as `"x86_64/AVX2"`. It is a diagnostic hint only: `memchr` chooses its backend internally, and the class helpers are scalar whatever the label says.

## What's Next

To understand what the parser builds under the hood, continue with [Inside the Document](internals.md).
