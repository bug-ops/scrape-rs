# Upgrading from 0.3 to 0.4

Version 0.4 adds [byte input](../basics/parsing.md#parse-bytes), [XML](../basics/parsing.md#parse-xml), streaming in every language and more selectors, and it changes some behavior you may depend on. This page lists what to change. The [changelog](https://github.com/bug-ops/scrape-rs/blob/main/CHANGELOG.md) has the full list with pull requests.

Read [Everyone](#everyone) first, then the section for your language or the [command-line tool](#command-line-tool).

## Everyone

### HTML parsing has limits

A tag with more than 1024 attributes, or a document whose error recovery creates more than 100000 extra nodes, is now rejected, like a document nested deeper than 512 levels. Python, Node.js and WebAssembly raise an error. Rust's `Soup::parse` and `Soup::parse_fragment` return an **empty** document.

Raise the limits with `max_attributes` and `max_extra_nodes` (`maxAttributes`, `maxExtraNodes`) if your input needs it; see [Configuration](../intermediate/configuration.md#max_attributes-limit-attributes-per-tag). A selector string with more than 256 combinators in total is invalid.

### Extracted values can differ

| What | In 0.4 | What to do |
|------|--------|------------|
| Namespaced attributes | Keyed with their prefix: `xlink:href` | Ask for `xlink:href`, not `href` |
| `script`, `style` and other raw text | Serialized as written, no longer escaped | Do not unescape the output of `inner_html` or `outer_html` for these |
| `title` | Ignores the `<title>` of inline SVG | Nothing, unless you relied on it |
| `<selectedcontent>` | Filled with the selected option, which adds to the text of that `select` | Read the `option` elements instead of the `select` text |
| `attrs` | Source order | Nothing |

`:nth-child`, `of-type` and `:scope` selectors that returned wrong results in 0.3 are fixed, so their matches can differ too.

## Rust

### Removed and replaced

| 0.3 | 0.4 |
|-----|-----|
| `parallel::parse_batch(&docs)`, `parse_batch_owned` | `parallel::parse_batch_with_config(&docs, &SoupConfig::default())`, which returns one `Result` per document |
| `ParseConfig` | [`SoupConfig`](../intermediate/configuration.md) |
| `ParseError` fields `span`, methods `column()`, `span_context()` | A `line` field and `ParseError::line()` |
| `ParseError::EncodingError` | Removed; [`Soup::parse_bytes`](../basics/parsing.md#parse-bytes) reports replaced input in its `EncodingReport` |
| `Error::StreamingSelectorError` | `Error::Streaming`, or `Error::StreamingMemoryLimit` |
| `Error::NotFound`, `Error::AttributeNotFound` | Removed; absence is `None` |
| `NodeType`, `ElementMarker`, `TextMarker`, `CommentMarker` | Removed; match on `NodeKind` |
| `OptimizationHint::UseIdSelector`, `PreferChildCombinator` | Removed |
| `simd` feature and module | Removed; see [Feature Flags](../reference/feature-flags.md#removed-features) |
| Mutating methods of a `Building` document | Private; only the parser builds a tree |

`Soup::from_file` now also fails when the file content passes a parser limit.

```rust,ignore
// 0.3
let soups = parse_batch(&pages);
```

```rust
use scrape_core::{Soup, SoupConfig, parallel::parse_batch_with_config};

let pages = ["<p>a</p>", "<p>b</p>"];
let soups: Vec<Soup> = parse_batch_with_config(&pages, &SoupConfig::default())
    .into_iter()
    .collect::<Result<_, _>>()?;
assert_eq!(soups.len(), 2);
# Ok::<(), scrape_core::ParseError>(())
```

### Attributes and node kinds

`NodeKind::attributes` and `Tag::attrs` return [`Attributes`](https://docs.rs/scrape-core/latest/scrape_core/struct.Attributes.html), an ordered list, instead of a `HashMap`. `get`, `contains_key`, `len` and `iter` work as before; `iter` yields `(&str, &str)` in source order. `NodeKind::Element` has a new `namespace` field, so add `..` to patterns that name every field.

### Streaming

`on_end_tag` handlers receive a `&mut StreamingEndTag` instead of the tag name:

```rust,ignore
// 0.3
streaming.on_end_tag("div", |name| {
    println!("{name}");
    Ok(())
})?;
```

```rust
use scrape_core::StreamingSoup;

let mut streaming = StreamingSoup::new();
streaming.on_end_tag("div", |end| {
    println!("{}", end.tag_name());
    Ok(())
})?;
# Ok::<(), scrape_core::Error>(())
```

Handlers also behave differently:

- Selectors with combinators or positional pseudo-classes such as `:first-child` are rejected when you register them. Match a single tag and keep the surrounding state in your handler, or use `Soup`.
- `get_attribute` and `attributes` return **decoded** values. Escape them before you insert them as HTML.
- `set_attribute` takes unescaped text. Remove any escaping you did yourself.
- Attribute selectors compare decoded values.
- Memory is limited to 64 MiB. Raise it with `StreamingConfig::max_memory`, or see [pass through](../advanced/streaming.md#pass-through-at-the-limit).
- UTF-16 input is an error.
- `StreamingStats` has a new field, `passed_through`, which breaks an exhaustive destructuring.

## Python

- Selector errors no longer start with `Invalid CSS selector: `. Match on the exception type, `ValueError`, not on the text.
- A `Tag` is always truthy. In 0.3 a `Tag` without child elements was falsy, so replace `if tag:` with `if len(tag):` where you meant "has children".

## Node.js and WebAssembly

- Node.js 22 or later is required.
- Selector errors no longer start with `Invalid CSS selector: `. In Node.js, check `error.code === 'InvalidArg'` instead.
- Arguments and configuration values of the wrong type or out of range throw. In 0.3 some were accepted or converted.
- Calling `Soup` without `new` throws in Node.js.

## Command-line tool

### Output shape

| Option | 0.4 | What to do |
|--------|-----|------------|
| `-o json` with a file name shown | One `{"file": ..., "results": ...}` document per input, also when nothing matches | Read the output line by line and take `.results`, or pass `--no-filename` |
| `-o csv` with a file name shown | A first column, `file`, in one table with one header | Adjust column positions |
| `-s` | Output follows the order of the options; names must be unique | Remove duplicate names |
| `-a` | Elements without the attribute are left out of text and HTML output | Use `-o json` to get `null` in their place |
| Output to a terminal | Control characters, CR included, are shown escaped | Pipe or redirect to get the bytes unchanged |

### Rejected invocations and exit codes

- `-H` with `--no-filename`, and `-i` with extraction options such as `-s` or `-o`, are rejected.
- `--url` together with input files exits with code `2`.
- Input over a parse limit exits with code `2`. The CLI has no option to raise the limits.

### `--url`

- A page without a declared charset is read from its byte order mark or `meta`, else as UTF-8 if valid and as windows-1252 if not. Use `--encoding` to override a wrong charset.
- A header charset that cannot be decoded exits with code `2`.
- A SOCKS or unparsable proxy setting fails the fetch instead of connecting directly.

The [exact decoding rules](../reference/cli-options.md#decoding-a-fetched-page) are in the reference.

## What's Next

Check the [Feature Flags](../reference/feature-flags.md) page for what each package enables in 0.4.
