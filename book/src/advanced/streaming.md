# Streaming Parser

A normal `Soup` keeps the whole document in memory so you can query it as often as you like. That is the wrong tool for a multi-gigabyte log of HTML pages or for an HTML proxy that must rewrite pages on the fly. The streaming parser reads HTML in chunks, calls your handlers when it sees matching elements, and keeps no document tree. This chapter shows how to extract data, rewrite HTML, and feed it from a reader.

The streaming parser is built on Cloudflare's `lol_html`. It is available from **Rust only**, behind the `streaming` feature:

```toml
[dependencies]
scrape-core = { version = "0.3", features = ["streaming"] }
```

## Prerequisites

- [Core Concepts](../getting-started/concepts.md) and the `Soup` basics.
- Comfort with Rust closures: handlers must be `Send + 'static`.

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

`on_end_tag(selector, |name| ...)` runs when a matching element's end tag is seen. Void elements such as `<br>` and implicitly closed elements, such as an `<li>` ended by the next one, have no end tag and never reach it.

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

Handler selectors use `lol_html`'s matcher, a **smaller** language than the one `Soup` accepts. These work: type, `*`, `.class`, `#id`, attribute selectors including `^=`, `$=`, `*=` and the `i` flag, descendant and `>` combinators, `:not(...)`, and selector lists. These are rejected when you register the handler, with an `Error::StreamingSelectorError` that names the problem:

- sibling combinators `+` and `~`
- some pseudo-classes, for example `:empty` and `:last-child`
- pseudo-elements and empty selectors

Selectors compare an attribute value as it is written in the source, while `get_attribute` returns it decoded ([#438](https://github.com/bug-ops/scrape-rs/issues/438)). For `<a href="?a=1&amp;b=2">`, the selector `a[href="?a=1&amp;b=2"]` matches and `a[href="?a=1&b=2"]` does not. The same applies to `.class` and `#id`.

Registration returns the error, so an unsupported selector shows up at start-up:

```rust
use scrape_core::{Error, StreamingSoup};

let mut streaming = StreamingSoup::new();
let rejected = streaming.on_element("h1 + p", |_| Ok(()));
assert!(matches!(rejected, Err(Error::StreamingSelectorError { .. })));
```

## Errors and limits

- A handler that returns `Err` stops the stream. The failing `write` returns that error, and every later call fails with `Error::InvalidStreamingState`, because the underlying rewriter cannot be reused after a failure.
- `StreamingConfig::new().buffer_size(n)` sets the initial parsing buffer (default 8 KiB, at most 1 MiB is preallocated); the buffer still grows when the input needs it. `strict_mode(true)` asks the parser to fail on malformed input instead of recovering.
- Memory is **not constant**. It grows with the number of open (unclosed) elements and with the length of an unterminated tag or token, such as a tag that spans chunks. Neither is capped, so limit the size of untrusted input yourself.

## Choosing between `Soup` and streaming

| You need | Use |
|----------|-----|
| Several queries on one document, navigation, `closest`, sibling and counting selectors | `Soup` |
| One pass over a huge input, with extraction by simple selectors | `StreamingSoup` |
| To modify HTML while passing it through | `StreamingSoup` |
| Python, Node.js, WebAssembly, or the CLI | `Soup` (streaming is Rust only) |

## What's Next

The `simd` feature, covered in [Byte-Scanning Helpers](simd.md), is smaller than its name suggests; read it to know whether you need it.
