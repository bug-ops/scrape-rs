# Parsing HTML

Every workflow starts by turning HTML text into a `Soup`. This chapter shows each way to do that, what the parser does with broken or empty input, and how to look at the result.

## Prerequisites

- scrape-rs [installed](../getting-started/installation.md).
- The vocabulary from [Core Concepts](../getting-started/concepts.md).

## Parse a string

**Rust**

```rust
use scrape_core::Soup;

let soup = Soup::parse("<html><body><h1>Hello</h1></body></html>");
assert_eq!(soup.find("h1")?.expect("an h1").text(), "Hello");
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
from scrape_rs import Soup

soup = Soup("<html><body><h1>Hello</h1></body></html>")
print(soup.find("h1").text)  # Hello
```

**Node.js**

```javascript
import { Soup } from '@fast-scrape/node';

const soup = new Soup('<html><body><h1>Hello</h1></body></html>');
console.log(soup.find('h1').text); // Hello
```

**WebAssembly**

```javascript
import init, { Soup } from '@fast-scrape/wasm';

await init();
const soup = new Soup('<html><body><h1>Hello</h1></body></html>');
console.log(soup.find('h1').text); // Hello
```

The input here is a string (`&str` in Rust). If you have bytes in another or an unknown encoding, [parse the bytes](#parse-bytes) instead.

## Parse a file

Rust, Python, and Node.js can read a file for you. WebAssembly has no file system; fetch the text yourself and pass it to `new Soup(...)`.

**Rust**

```rust
use scrape_core::Soup;

let path = std::env::temp_dir().join("scrape-rs-book-page.html");
std::fs::write(&path, "<title>Saved</title><p>Body</p>")?;

let soup = Soup::from_file(&path)?;
assert_eq!(soup.title().as_deref(), Some("Saved"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

`from_file` fails when the file cannot be read, and also when its content exceeds a parser limit such as the maximum depth.

**Python**

```python
soup = Soup.from_file("page.html")  # a str or os.PathLike[str], such as pathlib.Path
```

**Node.js**

```javascript
const soup = Soup.fromFile('page.html');
```

A missing or unreadable file is an error: `scrape_core::Error::Io` in Rust, `ValueError` in Python, and an `Error` with code `GenericFailure` in Node.js. A file that is not valid UTF-8 fails the same way; read its bytes and [parse them](#parse-bytes).

## Parse bytes

Downloaded pages are not always UTF-8. Give the parser the bytes and it picks the encoding the way a browser does, by the first rule that applies:

1. a byte order mark;
2. the label you pass, such as the charset of an HTTP `Content-Type` header;
3. a `meta` declaration in the first 1024 bytes;
4. the fallback you pass, or by default UTF-8 if the bytes are valid UTF-8 and windows-1252 otherwise.

A label that names no encoding is ignored. Labels and decoders are those of the WHATWG Encoding Standard. Malformed input becomes U+FFFD and is reported, not rejected.

**Rust** needs the `encoding` feature (`scrape-core = { version = "0.4", features = ["encoding"] }`):

```rust
use scrape_core::{DecodeOptions, EncodingSource, Soup, SoupConfig};

let options = DecodeOptions::new().label("windows-1251");
let (soup, report) = Soup::parse_bytes(b"<p>\xcf</p>", &options, SoupConfig::default())?;

assert_eq!(soup.text(), "П");
assert_eq!(report.name, "windows-1251");
assert_eq!(report.source, EncodingSource::Caller);
assert!(!report.had_replacements);
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
soup = Soup.from_bytes(b"<p>\xcf</p>", "windows-1251")  # also: fallback=..., config=...
print(soup.text)             # П
print(soup.encoding.name)    # windows-1251
print(soup.encoding.source)  # caller
```

**Node.js and WebAssembly** take a `Buffer` or `Uint8Array`:

```javascript
const soup = Soup.fromBytes(bytes, { encoding: 'windows-1251' }); // also: fallback
console.log(soup.encoding); // { name: 'windows-1251', source: 'caller', hadReplacements: false }
```

`encoding` is `None` (`null`) for a document parsed from a string. Fragments and batches take bytes too: `Soup::parse_fragment_bytes` (`Soup.parse_fragment_bytes`, `Soup.parseFragmentBytes`) and [`parse_batch_bytes`](../advanced/batch.md#documents-as-bytes) (`parseBatchBytes`). The CLI has [`--encoding`](../advanced/cli.md#other-encodings).

## Parse XML

Feeds and sitemaps are not HTML: the HTML parser lowercases names and moves elements. `parse_xml` keeps names, prefixes, `xmlns` attributes and case as written, on the same `Soup` type. In Rust it needs the `xml` feature.

```rust
use scrape_core::{Soup, SoupConfig};

let feed = r#"<rss><channel><item><media:title><![CDATA[a < b]]></media:title></item></channel></rss>"#;
let soup = Soup::parse_xml(feed, SoupConfig::default())?;

let titles = soup.select_text("item > media\\:title")?;
assert_eq!(titles, ["a < b"]);
# Ok::<(), scrape_core::Error>(())
```

In Python it is `Soup.parse_xml(xml)`, in Node.js and WebAssembly `Soup.parseXml(xml)`. The input is text that is already decoded.

- Selectors match names ignoring ASCII case. A prefix is part of the name and is written escaped, as in `media\:title`.
- The XML declaration, the doctype and processing instructions are dropped. DTD entities are never expanded, and an unknown entity such as `&nbsp;` stays as written.
- `:link`, form state pseudo-classes, `:lang()` and `title()` never match.
- `to_html()` writes XML without a declaration and with explicit end tags, which need not equal the input byte for byte. Tabs and line breaks in attribute values, and carriage returns in text, are written as character references.

By default malformed input is read as far as it can be: a bare `&` is text, a `<` that starts no tag, comment, CDATA section, doctype or processing instruction (`1 < 2`, `<3`, `<>`) is text, an end tag closes every element down to its ancestor, and elements open at the end are closed. A `<` before a name starts a tag, so the `<y` of `x<y and more` is not text. An unfinished tag, comment, CDATA section, doctype or processing instruction ends the input. With strict mode the first malformation is an error.

**Warning:** do not insert the `to_html()` (`toHtml()`) output of an XML document into an HTML page, even for input that looks harmless as XML. HTML ends the comment `<!--> <img src=x onerror=alert(1)> -->` at `<!-->`, which makes the `img` live, and the default recovery keeps element names that an HTML parser reads as tags with attributes.

## The parser repairs broken HTML

scrape-rs follows the HTML5 parsing algorithm, so input that a browser would accept is accepted here. Unclosed tags are closed, missing structure is added, and stray end tags are ignored:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<p>one<p>two<div>three");
assert_eq!(
    soup.to_html(),
    "<html><head></head><body><p>one</p><p>two</p><div>three</div></body></html>"
);
# Ok::<(), scrape_core::Error>(())
```

`to_html()` (`toHtml()` in JavaScript) serializes the repaired tree. It is the quickest way to see what the parser understood when a selector does not match what you expect.

> **Note.** Serialization keeps attributes in source order. Text is escaped, except inside the elements whose content the parser does not decode (`script`, `style`, `xmp`, `iframe`, `noembed`, `noframes`, `plaintext`, `noscript`), which is written as it is. `to_html()` does not sanitize: do not treat its output as safe for untrusted input.

## Empty input

Empty or whitespace-only input is not an error. It gives you an empty document with no root:

```rust
use scrape_core::Soup;

let soup = Soup::parse("   \n");
assert!(soup.root().is_none());
assert!(soup.find("p")?.is_none());
assert_eq!(soup.to_html(), "");
# Ok::<(), scrape_core::Error>(())
```

Python does the same: `Soup("").root` is `None` and `find` returns `None`.

## When parsing can fail

By default parsing is forgiving and fails only when a document passes a limit: it nests deeper than 512 levels, has more than 1024 attributes on one tag, or makes error recovery create more than 100000 extra nodes. The last two apply to HTML, not to XML. The behavior differs by language:

| Language | Input over a limit |
|----------|--------------------|
| Rust `Soup::parse` | Returns an **empty** document, silently |
| Rust `Soup::parse_with_config` | Returns `Err(ParseError::MaxDepthExceeded { .. })`, `TooManyAttributes` or `TooManyNodes` |
| Python, Node.js, WebAssembly | Constructor throws (`ValueError` in Python, `Error` in JavaScript) |

Rust's infallible `Soup::parse` hides this case, so use `parse_with_config` when you handle untrusted input and need to tell "empty page" from "rejected page". [Configuration](../intermediate/configuration.md) shows how, together with strict mode.

## Check the result

A few cheap calls tell you what you got:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<html><head><title>Docs</title></head><body><p>Hi</p></body></html>");

assert_eq!(soup.title().as_deref(), Some("Docs"));
assert_eq!(soup.root().and_then(|r| r.name().map(str::to_owned)).as_deref(), Some("html"));
assert!(soup.text().contains("Hi"));
```

`title` is the text of the first HTML `<title>` element, exactly as written (not trimmed); the `<title>` of an inline SVG does not count. `root` is the top element, usually `html`. `text` is every text node concatenated.

## What's Next

You can parse input. [Selecting Elements](selecting.md) shows how to find the parts you care about.
