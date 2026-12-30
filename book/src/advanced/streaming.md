# Streaming Parser

A normal `Soup` keeps the whole document in memory so you can query it as often as you like. That is the wrong tool for a multi-gigabyte log of HTML pages or for an HTML proxy that must rewrite pages on the fly. The streaming parser reads HTML in chunks, calls your handlers when it sees matching elements, and keeps no document tree. This chapter shows how to extract data, rewrite HTML, and feed it from a reader.

The streaming parser is built on Cloudflare's `lol_html` and is available in Rust, Python, Node.js, WebAssembly, and, for attribute values, the [command-line tool](cli.md#stream-attribute-values). In Rust it is behind the `streaming` feature; the Python, Node.js, and WebAssembly packages include it:

```toml
[dependencies]
scrape-core = { version = "0.4", features = ["streaming"] }
```

## Prerequisites

- [Core Concepts](../getting-started/concepts.md) and the `Soup` basics.
- Rust: comfort with closures, because handlers must be `Send + 'static`.

## Python, Node.js, and WebAssembly

The bindings share one shape: create a `StreamingSoup`, register handlers, `write` the chunks, and call `end`. The bytes that `write` and `end` return, put together, are the rewritten document. If you only extract, ignore them.

**Python**

```python
from scrape_rs import StreamingSoup

links = []

def visit(element):
    links.append(element.get_attribute("href"))
    element.set_attribute("rel", "noopener")

stream = StreamingSoup()
stream.on_element("a[href]", visit)

output = stream.write(b"<p><a hr")          # a tag may be split across chunks
output += stream.write(b"ef=/one>One</a></p>")
output += stream.end()

print(links)   # ['/one']
print(output)  # b'<p><a href=/one rel="noopener">One</a></p>'
```

**Node.js**

```javascript
import { StreamingSoup } from '@fast-scrape/node';

const links = [];
const stream = new StreamingSoup();
stream.onElement('a[href]', element => {
  links.push(element.getAttribute('href'));
  element.setAttribute('rel', 'noopener');
});

const output = Buffer.concat([
  stream.write(Buffer.from('<p><a hr')),
  stream.write(Buffer.from('ef=/one>One</a></p>')),
  stream.end(),
]);

console.log(links);             // [ '/one' ]
console.log(output.toString()); // <p><a href=/one rel="noopener">One</a></p>
```

In WebAssembly the code is the same after `await init()`, with `Uint8Array` in and out (`new TextEncoder().encode(...)`).

`on_text(selector, handler)` (`onText`) receives the text inside matching elements, as written in the source and possibly in several pieces. `on_end_tag(selector, handler)` (`onEndTag`) receives the [end tag](#text-and-end-tags) of a matching element, with `tag_name()` (`tagName()`), `before(content)` and `after(content)`; `on_pass_through(handler)` (`onPassThrough`) runs at the switch to [pass-through](#pass-through-at-the-limit) and gets an `append(content)`. `on_doctype`, `on_comment` and `on_document_end` (`onDoctype`, `onComment`, `onDocumentEnd`) are the [document handlers](#doctype-comments-and-the-end-of-the-document): a comment has `text()`, `remove()` and `replace(content)`, and the end has `append(content)`. All content takes `html=True` or `{ html: true }` as in the element methods, and each of these objects, like an element, can be used only inside its handler.

Two options mirror the Rust configuration: `encoding` for the [label of the input](#encoding), and `pass_through_on_memory_limit` (`passThroughOnMemoryLimit`) to [pass the rest through](#pass-through-at-the-limit), after which `passed_through` (`passedThrough`) is true. The flag is false before the first `write`, is updated by every call and stays true once set; inside a handler it shows the value from before the current call.

The element methods are those of the [Rust table](#rewrite-html), in the casing of the language (`getAttribute`, `setInnerContent`). Four things differ:

- **Content is escaped by default.** Pass `html=True` in Python or `{ html: true }` in JavaScript to insert markup.
- **The element lives only inside its handler.** Edits are applied when the handler returns, and any later use of the element raises.
- **Handlers are synchronous.** A handler that returns a promise (every `async` JavaScript function does) or a Python coroutine or other awaitable ends the stream with a `TypeError`. Read what you need before the first `write`.
- **An absent attribute** is `None` in Python, `null` in Node.js, and `undefined` in WebAssembly.

In Node.js and WebAssembly, in a long synchronous loop that creates many streams, yield between documents (for example `await new Promise(resolve => setImmediate(resolve))` in Node.js, or `setTimeout` in a browser), because handler scopes are held until the current job ends.

The memory limit is the `max_memory` argument in Python (`StreamingSoup(max_memory=...)`) and the `maxMemory` option in JavaScript (`new StreamingSoup({ maxMemory })`, at most 4294967295).

Errors behave the same way in all three:

| Situation | What you get |
|-----------|--------------|
| Rejected selector | Python `ValueError`, Node.js code `InvalidArg`, WebAssembly `Error` |
| A handler throws | That exception, unchanged, from `write` or `end`. The stream is then unusable |
| A handler returns a promise or another awaitable | `TypeError` from `write` or `end`; the stream is then unusable |
| A handler registered after the first `write` | An error |
| `write` or `end` after `end` or after a failure | An error |
| Any use of the stream from inside a handler | An error: "the stream cannot be used while it processes a chunk" |
| The memory limit is exceeded | An error; the stream is then unusable |
| An edit needs a [missing end tag](#elements-without-an-end-tag) | Python `RuntimeError`, Node.js code `GenericFailure`, WebAssembly `Error`, from `write` or `end`; the message names the tag |

The rest of this chapter uses Rust. The sections on [selectors](#selectors-in-streaming-mode) and [limits](#errors-and-limits) apply to every language.

## Three states, enforced by the compiler

`StreamingSoup` moves through three states, each a different type:

```text
StreamingSoup<Idle> --start()--> StreamingSoup<Processing> --end()--> StreamingSoup<Finished>
register handlers                 write chunks                        read statistics
```

You can only register handlers while idle, only write chunks while processing, and only read the statistics when finished. Calling a method in the wrong state does not compile.

## Extract data

Register a handler for a selector, start, write the bytes in any chunking, and end. Because handlers outlive the call that registers them, share results through `Arc<Mutex<_>>`:

```rust
use std::sync::{Arc, Mutex};

use scrape_core::StreamingSoup;

let links = Arc::new(Mutex::new(Vec::<String>::new()));

let mut streaming = StreamingSoup::new();
let sink = Arc::clone(&links);
streaming.on_element("a[href]", move |element| {
    if let Some(href) = element.get_attribute("href") {
        sink.lock().expect("handler lock").push(href);
    }
    Ok(())
})?;

let mut processor = streaming.start();
processor.write(b"<p><a hr")?;                        // a tag may be split across chunks
processor.write(b"ef='/one'>One</a><a href=/two>Two</a></p>")?;
let finished = processor.end()?;

assert_eq!(*links.lock().expect("lock"), ["/one", "/two"]);
assert_eq!(finished.stats().elements_count, 2);
assert!(finished.stats().bytes_processed > 0);
# Ok::<(), scrape_core::Error>(())
```

`on_element` handlers receive a `StreamingElement` with `tag_name()`, `get_attribute(name)`, `has_attribute(name)`, and `attributes()`. Attribute values are decoded, as in `Soup`, and `set_attribute` takes plain text. Return `Ok(())`, or an `Err` to abort the stream.

## Text and end tags

`on_text` receives the text inside matching elements, including text of nested elements. A single text node may arrive in several calls, one per chunk, so append to a buffer. Text is passed **as written**: `&amp;` is not decoded.

```rust
use std::sync::{Arc, Mutex};

use scrape_core::StreamingSoup;

let text = Arc::new(Mutex::new(String::new()));

let mut streaming = StreamingSoup::new();
let sink = Arc::clone(&text);
streaming.on_text("p", move |chunk| {
    sink.lock().expect("lock").push_str(chunk);
    Ok(())
})?;

let mut processor = streaming.start();
processor.write(b"<p>Hello &amp; <b>wor")?;
processor.write(b"ld</b></p><p>two</p>")?;
processor.end()?;

assert_eq!(*text.lock().expect("lock"), "Hello &amp; worldtwo");
# Ok::<(), scrape_core::Error>(())
```

`on_end_tag` runs when a matching element's end tag is seen. Void elements such as `<br>` and implicitly closed elements, such as an `<li>` ended by the next one, have no end tag and never reach it.

The handler gets a `StreamingEndTag`: `tag_name()` is the lowercase name, `before(content, kind)` inserts at the end of the element's content and `after(content, kind)` right after the element. Several `before` calls appear in call order; a later `after` call lands closer to the end tag. What happens to these insertions when another handler removes or replaces the element is undefined.

```rust
use std::sync::mpsc;

use scrape_core::{ContentType, StreamingSoup};

let (sender, receiver) = mpsc::channel();
let mut streaming = StreamingSoup::new();
streaming.on_end_tag("p", |end| {
    end.before(" (end)", ContentType::Text);
    end.after("<hr>", ContentType::Html);
    Ok(())
})?;

let mut processor = streaming.start_with_output(move |bytes| {
    sender.send(bytes.to_vec()).expect("receiver alive");
});
processor.write(b"<p>a</p>")?;
processor.end()?;

let output = String::from_utf8(receiver.iter().flatten().collect())?;
assert_eq!(output, "<p>a (end)</p><hr>");
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Rewrite HTML

Pass a sink to `start_with_output` and the rewritten bytes flow to it as they are produced. Inside a handler you can change attributes and content:

```rust
use std::sync::mpsc;

use scrape_core::{ContentType, StreamingSoup};

let (sender, receiver) = mpsc::channel();
let mut streaming = StreamingSoup::new();

streaming.on_element("a", |el| el.set_attribute("rel", "noopener"))?;
streaming.on_element("script", |el| {
    el.remove();
    Ok(())
})?;
streaming.on_element("h1", |el| {
    el.prepend("<i>*</i>", ContentType::Html);
    el.append(" (new)", ContentType::Text);
    Ok(())
})?;

let mut processor = streaming.start_with_output(move |bytes| {
    sender.send(bytes.to_vec()).expect("receiver alive");
});
processor.write(b"<h1>Title</h1><a href=x>Link</a><script>bad()</script>")?;
processor.end()?;

let output = String::from_utf8(receiver.iter().flatten().collect())?;
assert_eq!(output, r#"<h1><i>*</i>Title (new)</h1><a href=x rel="noopener">Link</a>"#);
# Ok::<(), Box<dyn std::error::Error>>(())
```

The editing methods on `StreamingElement` are:

| Method | Effect |
|--------|--------|
| `set_attribute(name, value)`, `remove_attribute(name)` | Change attributes |
| `before(content, kind)`, `after(content, kind)` | Insert next to the element |
| `prepend(content, kind)`, `append(content, kind)` | Insert inside, at the start or end |
| `set_inner_content(content, kind)` | Replace everything inside |
| `replace(content, kind)` | Replace the element itself |
| `remove()`, `remove_and_keep_content()` | Delete the element, or unwrap it |

`kind` is `ContentType::Text` (escaped) or `ContentType::Html` (inserted as markup). Elements you do not touch are written out unchanged. `start()` without a sink discards the output, which is what you want for extraction only.

### Elements without an end tag

The stream does not infer optional end tags. A non-void element written without its own, such as `<p>x` or an `<li>` followed by the next one, stays open until the end tag of an enclosing element closes it or the input ends, so everything up to there counts as its content.

`append`, `after`, `set_inner_content`, `replace`, `remove` and `remove_and_keep_content` need the end tag of the element. If it has none, the stream fails with `Error::MissingEndTag`: the `write` that reads an enclosing end tag returns it, or `end` does if the input ends first. The stream is unusable then, and the output passed to the sink is incomplete, so discard it.

```rust
use scrape_core::{Error, StreamingSoup};

let mut streaming = StreamingSoup::new();
streaming.on_element("li", |el| {
    el.remove();
    Ok(())
})?;

let error = streaming.start().write(b"<ul><li>a<li>b</ul>").unwrap_err();
assert!(matches!(error, Error::MissingEndTag { tag_name } if tag_name == "li"));
# Ok::<(), scrape_core::Error>(())
```

`before`, `prepend` and attribute edits need no end tag. Void elements such as `<br>` and `<img>` and self-closing SVG and MathML elements have no content, so every edit of them works.

Two cases are not detected:

- Only the names of the tags are compared, so an element that HTML closed before its literal end tag passes the check. A browser ends the paragraph of `<p>x<div>keep</div></p>z` at `<div>`, yet removing `p` gives `z`: the `div` goes too, without an error.
- Nothing is checked after a switch to [pass-through](#pass-through-at-the-limit), where `stats().passed_through` is the only sign of an incomplete edit.

## Feed it from a reader

Loop over any `Read` source with a fixed-size buffer, so the whole document never sits in memory:

```rust
use std::io::Read;

use scrape_core::StreamingSoup;

let mut streaming = StreamingSoup::new();
streaming.on_element("li", |_| Ok(()))?;
let mut processor = streaming.start();

let mut source = std::io::Cursor::new(b"<ul><li>a</li><li>b</li><li>c</li></ul>".to_vec());
let mut buffer = [0u8; 8];
loop {
    let read = source.read(&mut buffer)?;
    if read == 0 {
        break;
    }
    processor.write(&buffer[..read])?;
}

assert_eq!(processor.end()?.stats().elements_count, 3);
# Ok::<(), Box<dyn std::error::Error>>(())
```

`write_all(chunks)` writes an iterator of byte slices. Replace the `Cursor` with a `File` or a network stream in real code.

## Selectors in streaming mode

An element is matched **from its start tag alone**, so a handler selector is a smaller language than the one `Soup` accepts. These work: type, `*`, `.class`, `#id`, attribute selectors including `^=`, `$=`, `*=` and the `i` flag, `:not(...)` of those, and selector lists. These are rejected when you register the handler (in Rust with `Error::Streaming`, whose source chain names the problem):

- combinators (descendant, `>`, `+`, `~`) and positional pseudo-classes such as `:first-child` and `:nth-child()`
- `:has()`, `:is()`, form states such as `:checked`, and `:-scrape-contains()`
- pseudo-elements and empty selectors

Character references in attribute, class and ID values are decoded before the comparison, as in `Soup`: for `<a href="?a=1&amp;b=2">`, the selector `a[href="?a=1&b=2"]` matches.

Two limits apply:

- A non-ASCII value in a selector matches reliably only when the page is UTF-8, or the encoding comes from the [`encoding`](#encoding) option or a byte order mark. With an encoding declared in `meta` alone it can miss or match wrongly.
- A class, ID or attribute selector without a tag name, such as `.row`, makes the attributes of every tag count against the memory limit.

### The stream sees tags, not a tree

No document is built, so the elements that HTML implies do not exist: a `<tbody>` that is not written is not there, tags inside `<template>` match too, and misnested or repeated tags count as written. An `<li>` without `</li>` stays open as far as the stream knows, so `on_text("li", ..)` keeps receiving the text after it.

Registration returns the error, so an unsupported selector shows up at start-up:

```rust
use scrape_core::{Error, StreamingSoup};

let mut streaming = StreamingSoup::new();
let rejected = streaming.on_element("ul > li", |_| Ok(()));
assert!(matches!(rejected, Err(Error::Streaming(_))));
```

## Doctype, comments and the end of the document

Three handlers look at the document rather than at elements. Register them before the first write. `on_doctype` reads the name and the public and system identifiers, `on_comment` sees every comment and can `remove()` or `replace()` it, and `on_document_end` can `append()` after everything else.

```rust
use std::sync::mpsc;

use scrape_core::{ContentType, StreamingSoup};

let (sender, receiver) = mpsc::channel();
let mut streaming = StreamingSoup::new();
streaming.on_comment(|comment| {
    comment.remove();
    Ok(())
});
streaming.on_document_end(|end| {
    end.append("<!-- cleaned -->", ContentType::Html);
    Ok(())
});

let mut processor = streaming.start_with_output(move |bytes| {
    sender.send(bytes.to_vec()).expect("receiver alive");
});
processor.write(b"<p>a<!-- secret -->b</p>")?;
processor.end()?;

let output = String::from_utf8(receiver.iter().flatten().collect())?;
assert_eq!(output, "<p>ab</p><!-- cleaned -->");
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Encoding

The input is read as UTF-8 unless a byte order mark or a `meta` declaration says otherwise. `StreamingConfig::new().encoding("windows-1251")` passes a label such as the charset of a `Content-Type` header: it wins over `meta` and loses to a byte order mark, and an unknown label is ignored. An encoding that is not ASCII-compatible, such as UTF-16, is an error.

## Errors and limits

- An edit that needs a [missing end tag](#elements-without-an-end-tag) stops the stream with `Error::MissingEndTag`.
- A handler that returns `Err` stops the stream. The failing `write` returns that error, and every later call fails with `Error::InvalidStreamingState`, because the underlying rewriter cannot be reused after a failure.
- `StreamingConfig::new().buffer_size(n)` sets the initial parsing buffer (default 8 KiB, at most 1 MiB is preallocated); the buffer still grows when the input needs it. `strict_mode(true)` asks the parser to fail on malformed input instead of recovering.
- Memory is **not constant**, but it is capped: 64 MiB by default. Past the limit, `write` or `end` returns `Error::StreamingMemoryLimit`, and later calls return `Error::InvalidStreamingState`. To keep the data flowing instead, see [pass through](#pass-through-at-the-limit).

Two things count against the limit:

- every element that has not had its own end tag so far, up to 128 bytes each, whether or not a selector matches it;
- an unfinished token that a handler has to see whole, held across chunks: a tag that a selector can match, or a comment inside an element with a text handler. With `on_comment` every comment is held, and with `on_doctype` every doctype.

The length of the document alone does not count. HTML that omits optional end tags does: about 524,000 open elements reach the default, for example that many `<li>x` in one list. A very large tag, such as one with a huge inline `data:` URL, can reach it too when it arrives in more than one chunk. At most a quarter of the limit is preallocated for the parsing buffer, so a limit below about 4 KiB can be too small for any input. Raise the limit for such input:

```rust
use scrape_core::{StreamingConfig, StreamingSoup};

let config = StreamingConfig::new().max_memory(256 * 1024 * 1024);
let _streaming = StreamingSoup::with_config(config);
```

### Pass through at the limit

With `on_memory_limit(MemoryLimitAction::PassThrough)`, everything accepted and not yet written goes to the output unchanged at the limit, later chunks go straight through, `write` and `end` succeed, and no element, text or document handler runs again, `on_document_end` included. `stats().passed_through` tells that it happened.

To act at the switch itself, register `on_pass_through`. It runs once, inside the `write` or `end` that reaches the limit, and only with this option; several handlers run in registration order. If it returns an error, that call fails with it and the stream is unusable. In Rust the held input has by then reached the sink; in Python, Node.js and WebAssembly the failing call raises and returns no output.

```rust
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use scrape_core::{MemoryLimitAction, StreamingConfig, StreamingSoup};

let switched = Arc::new(AtomicBool::new(false));
let config =
    StreamingConfig::new().max_memory(4096).on_memory_limit(MemoryLimitAction::PassThrough);
let mut streaming = StreamingSoup::with_config(config);
streaming.on_element("a", |_| Ok(()))?;
let flag = Arc::clone(&switched);
streaming.on_pass_through(move |_| {
    flag.store(true, Ordering::Relaxed);
    Ok(())
});

let mut processor = streaming.start();
processor.write(b"<a>1</a><a title='")?;
assert!(!switched.load(Ordering::Relaxed));
processor.write(&[b'x'; 8192])?;
assert!(switched.load(Ordering::Relaxed));
# Ok::<(), scrape_core::Error>(())
```

The handler's argument can `append(content, kind)`, which writes before the first unchanged byte. The switch can fall inside a comment, a tag or raw text such as a script, so appended content is not guaranteed to be read as markup, and a marker such as `<!-- cut -->` can end a comment early and expose its content. To be certain, use the handler only as a signal and append nothing.

**Warning:** never append untrusted data: escaping does not make it safe there, and inside a script `ContentType::Text` runs as code.

Without edits the output equals the input, except for text that a text handler reads: it is decoded and encoded again, so bytes that are malformed in the encoding, or are not the usual spelling of their character there, are not preserved. What is emitted of an element that a handler was removing or replacing at that moment is undefined.

**Warning:** do not use this with handlers that remove unsafe content: the rest of the document is not filtered, and whoever wrote the input can force the limit.

## Choosing between `Soup` and streaming

| You need | Use |
|----------|-----|
| Several queries on one document, navigation, `closest`, sibling and counting selectors | `Soup` |
| One pass over a huge input, with extraction by simple selectors | `StreamingSoup` |
| To modify HTML while passing it through | `StreamingSoup` |
| Encodings other than UTF-8 detected for you | `Soup` (see [byte input](../basics/parsing.md#parse-bytes)) |

## What's Next

To understand what `Soup` keeps in memory instead, read [Inside the Document](internals.md).
