# Error Handling

scrape-rs reports problems in a few well-defined ways. After this chapter you can tell which failures to expect, how each language surfaces them, and how to write code that recovers where recovery makes sense.

## Prerequisites

- [Core Concepts](../getting-started/concepts.md), in particular "nothing found is not an error".

## What can go wrong

Only four things fail:

| Failure | When |
|---------|------|
| Invalid selector | The selector text is not valid or uses an unsupported feature |
| Parse error | The document exceeds `max_depth`, `max_attributes` or `max_extra_nodes`, or is malformed under `strict_mode` |
| I/O error | A file cannot be read (`from_file` / `fromFile`) |
| Batch element error | One document of a batch fails to parse |

Everything else, including an empty document, a missing element, and a missing attribute, returns a normal "nothing" value.

Python and JavaScript also reject arguments of the wrong type, which Rust rules out at compile time. WebAssembly throws a `TypeError`, or a `RangeError` for a numeric option out of range, and stays usable afterwards.

## How each language reports them

| Failure | Rust | Python | Node.js | WebAssembly |
|---------|------|--------|---------|-------------|
| Invalid selector | `Err(QueryError::InvalidSelector)` | `ValueError` | `Error`, code `InvalidArg` | `Error` |
| Parse error | `Err(ParseError)` | `ValueError` | `Error`, code `InvalidArg` | `Error` |
| I/O error | `Err(Error::Io)` | `ValueError` | `Error`, code `GenericFailure` | not applicable |
| Batch element error | `Err` in that element's slot | `ValueError` naming the index | `Error` naming the index | `Error` naming the index |
| Missing attribute via `tag["x"]` | not applicable | `KeyError` | not applicable | not applicable |

Rust has three error types, each specific to the call that returns it:

| Type | Returned by |
|------|-------------|
| `QueryError` | `find`, `find_all`, `select`, `select_text`, `select_attr`, `closest`, `CompiledSelector::compile` |
| `ParseError` | `Soup::parse_with_config`, `Soup::parse_fragment_with_config`, `Soup::parse_bytes` |
| `Error` | `Soup::from_file` and streaming; wraps `ParseError`, `QueryError`, and `std::io::Error` |

`QueryError` and `ParseError` convert into `Error` with `?`, so a function that returns `Result<_, scrape_core::Error>` (or `Box<dyn std::error::Error>`) can use `?` on all of them. All three enums are `#[non_exhaustive]`: add a wildcard arm when you `match` on them.

Streaming adds `Error::Streaming` (a rejected selector or attribute name, or the parser could not go on), `Error::StreamingMemoryLimit`, `Error::InvalidStreamingState`, and `Error::HandlerError` for errors your handlers report.

## Invalid selectors

An invalid selector is almost always a programming mistake, so the usual response is to fix it, not to recover:

**Rust**

```rust
use scrape_core::{QueryError, Soup};

let soup = Soup::parse("<div>x</div>");

match soup.find("div[") {
    Err(QueryError::InvalidSelector { message, .. }) => println!("bad selector: {message}"),
    Err(other) => println!("other query error: {other}"),
    Ok(found) => println!("found: {}", found.is_some()),
}
```

**Python**

```python
try:
    soup.find("div[")
except ValueError as error:
    print(error)  # invalid selector at line 1, column 4: unexpected end of input
```

**Node.js**

```javascript
try {
  soup.find('div[');
} catch (error) {
  console.log(error.code, error.message); // InvalidArg invalid selector at line 1, column 4: unexpected end of input
}
```

All languages report the same text. Treat it as a hint for people, not as data. In Rust, `line()`, `column()` (counted in UTF-16 units), and `span()` on `QueryError` give the position of the token at fault, such as the name of an unsupported pseudo-class, and an empty span at the end of a selector that stops too early. An error inside `[...]` or a functional pseudo-class covers that whole construct, unless it is an unsupported name inside it.

When the selector comes from a user or a config file, validate it once at the boundary by compiling it. See [Compiled Selectors](compiled-selectors.md):

```rust
use scrape_core::CompiledSelector;

fn parse_user_selector(text: &str) -> Result<CompiledSelector, String> {
    CompiledSelector::compile(text).map_err(|e| format!("rejected selector {text:?}: {e}"))
}

assert!(parse_user_selector("a[href]").is_ok());
assert!(parse_user_selector("a:hover").is_err());
```

## Parse errors

Parse errors only occur in strict mode or when input passes a limit: the nesting depth (512 by default), the attributes on one tag (1024) or the extra nodes created by error recovery (100000). See [Configuration](configuration.md). Limit and strict-mode errors name the source line where the problem was first reported, for example `maximum nesting depth of 512 exceeded at line 1`; in Rust, `ParseError::line()` returns it. In Rust, `Soup::parse` hides them (it returns an empty document), so use `parse_with_config` whenever you need to know:

```rust
use scrape_core::{ParseError, Soup, SoupConfig};

fn load(html: &str) -> Result<Soup, ParseError> {
    Soup::parse_with_config(html, SoupConfig::default())
}

match load(&"<div>".repeat(600)) {
    Ok(_) => unreachable!("600 levels exceed the default limit of 512"),
    Err(ParseError::MaxDepthExceeded { max_depth, .. }) => assert_eq!(max_depth, 512),
    Err(other) => panic!("unexpected: {other}"),
}
```

In Python, Node.js, and WebAssembly the constructor always uses the checking path, so a document that passes a limit raises even without a custom configuration.

## Files

`Soup::from_file` returns `Error::Io` when the file is missing, unreadable, or not valid UTF-8:

```rust
use scrape_core::{Error, Soup};

let result = Soup::from_file(std::path::Path::new("/definitely/not/here.html"));
assert!(matches!(result, Err(Error::Io(_))));
```

In Python the same failure is a `ValueError` with the text `Failed to read file: ...` (not `OSError`).

## Batches

Batch parsing reports the position of the first failing document, so you can find it in your input list:

```python
from scrape_rs import parse_batch

try:
    parse_batch(["<p>ok</p>", "<div>" * 600])
except ValueError as error:
    print(error)  # document 1: maximum nesting depth of 512 exceeded at line 1
```

Rust's `parse_batch_with_config` instead returns one `Result` per document, so one bad page does not hide the others. See [Batch and Parallel Parsing](../advanced/batch.md).

## Command-line exit codes

The `scrape` tool maps these failures to exit codes: `0` matches found, `1` no matches, `2` runtime error (invalid selector, unreadable file or URL, document over a parse limit: nesting depth, attributes per tag or extra nodes), `4` invalid arguments. See [CLI Options and Exit Codes](../reference/cli-options.md).

## What's Next

One more input type remains: markup that is only a piece of a page. [HTML Fragments](fragments.md) shows how to parse snippets without the `<html><body>` wrapper.
