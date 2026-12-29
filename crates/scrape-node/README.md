# @fast-scrape/node

[![npm](https://img.shields.io/npm/v/@fast-scrape/node)](https://www.npmjs.com/package/@fast-scrape/node)
[![Node.js](https://img.shields.io/node/v/@fast-scrape/node)](https://www.npmjs.com/package/@fast-scrape/node)
[![TypeScript](https://img.shields.io/badge/TypeScript-Ready-blue)](https://www.typescriptlang.org/)
[![License](https://img.shields.io/npm/l/@fast-scrape/node)](../../LICENSE-MIT)

**2x faster** HTML parsing than Cheerio. Rust-powered with **300x faster** CSS selector queries.

## Installation

```bash
npm install @fast-scrape/node
```

<details>
<summary>Other package managers</summary>

```bash
yarn add @fast-scrape/node
pnpm add @fast-scrape/node
bun add @fast-scrape/node
```

</details>

**Note:** Includes TypeScript definitions. No separate `@types` package needed.

## Quick start

```typescript
import { Soup } from '@fast-scrape/node';

const soup = new Soup("<html><body><div class='content'>Hello, World!</div></body></html>");

const div = soup.find("div");
console.log(div.text);  // Hello, World!
```

## Usage

<details open>
<summary><strong>Find elements</strong></summary>

```typescript
import { Soup } from '@fast-scrape/node';

const soup = new Soup(html);

// Find first element by tag
const div = soup.find("div");

// Find all elements
const divs = soup.findAll("div");

// CSS selectors
for (const el of soup.select("div.content > p")) {
    console.log(el.text);
}
```

</details>

<details>
<summary><strong>Element properties</strong></summary>

```typescript
const element = soup.find("a");

const text = element.text;                    // Get text content
const html = element.innerHTML;               // Get inner HTML
const href = element.attr("href");            // Get attribute
```

</details>

<details>
<summary><strong>Selectors and text</strong></summary>

```typescript
import { Soup } from '@fast-scrape/node';

const soup = new Soup('<ul> <li><a href="/a">Buy</a></li> <li>Help</li> </ul>');

console.log(soup.findAll('li:has(a)').length);                    // 1
console.log(soup.selectAttr('a:-scrape-contains("Buy")', 'href')); // [ '/a' ]
console.log(soup.getText({ separator: '|', strip: true }));        // Buy|Help
```

</details>

<details>
<summary><strong>Bytes, async parsing, and streaming</strong></summary>

```typescript
import { Soup, StreamingSoup } from '@fast-scrape/node';

const decoded = Soup.fromBytes(Buffer.from([0x3c, 0x70, 0x3e, 0xcf]), { encoding: 'windows-1251' });
console.log(decoded.encoding?.name); // windows-1251

// Parse off the event loop; also Soup.fromFileAsync and parseBatchAsync
const soup = await Soup.parseAsync('<p>hi</p>');
console.log(soup.text); // hi

// Rewrite chunk by chunk
const stream = new StreamingSoup();
stream.onElement('a', el => el.setAttribute('rel', 'noopener'));
const output = Buffer.concat([stream.write(Buffer.from('<a href=/x>L</a>')), stream.end()]);
console.log(output.toString()); // <a href=/x rel="noopener">L</a>
```

The async functions accept an optional `AbortSignal`. It cancels only a parse that is still queued: a started parse
completes and resolves, so `AbortSignal.timeout` does not bound parse time.

In a long synchronous loop that creates many streams, yield between documents (for example `await new Promise(resolve => setImmediate(resolve))` in Node.js), because handler scopes are held until the current job ends.

A handler's element is valid only inside the handler, so do not use `async` handlers. The stream holds at most 64 MiB
(`maxMemory`); at the limit it fails, or copies the rest through with
`passThroughOnMemoryLimit`. It matches start tags as written, not a parsed document, so combinators are rejected.
`onEndTag`, `onDoctype`, `onComment`, `onDocumentEnd` and `onPassThrough` handle end tags, the document and the switch
to pass-through. See the
[streaming guide](https://github.com/bug-ops/scrape-rs/blob/main/book/src/advanced/streaming.md).

</details>

<details>
<summary><strong>XML</strong></summary>

```typescript
import { Soup } from '@fast-scrape/node';

const feed = Soup.parseXml('<rss><item><media:title>a</media:title></item></rss>');
console.log(feed.find('item > media\\:title').text); // a
```

Names keep their case and selectors match them ignoring ASCII case. A prefix is part of the name and is escaped.

</details>

<details>
<summary><strong>Parse errors and strict mode</strong></summary>

The constructor throws when the document nests deeper than `maxDepth` (default 512), has a tag with more
than `maxAttributes` attributes (1024) or needs more than `maxExtraNodes` extra nodes (100000). In strict
mode it also throws on malformed HTML, which includes a document without `<!DOCTYPE html>`. Empty input gives an
empty document.

```typescript
import { Soup } from '@fast-scrape/node';

try {
    new Soup("<div></span></div>", { strictMode: true });
} catch (error) {
    console.error(error.message);
}
```

</details>

<details>
<summary><strong>Batch processing</strong></summary>

```typescript
import { parseBatch } from '@fast-scrape/node';

// Process multiple documents in parallel
const documents = [html1, html2, html3];
const soups = parseBatch(documents);

for (const soup of soups) {
    console.log(soup.find("title")?.text);
}
```

`parseBatch()` throws on the first document that fails to parse and names its index.

**Tip:** Use `parseBatch()` for multiple documents. Uses all CPU cores via native threads.

</details>

<details>
<summary><strong>TypeScript</strong></summary>

Full TypeScript support with exported types:

```typescript
import { Soup, type SoupConfig } from '@fast-scrape/node';

function extractLinks(soup: Soup): string[] {
    return soup.select("a[href]").map(a => a.attr("href") ?? "");
}
```

</details>

## Requirements

- Node.js >= 22
- Platforms: macOS (arm64, x64), Linux (x64 and arm64, glibc and musl), Windows (x64, arm64)

## Performance

Compared to Cheerio (the popular Node.js choice):

| Test | @fast-scrape/node | Cheerio | Speedup |
|------|-------------------|---------|---------|
| Parse 100KB | 2.88 ms | 64.8 ms | **22x** |
| find(".item") | 45 ns | 422 µs | **9,333x** |
| select 5 levels | 0.89 µs | 4.4 µs | **4,940x** |
| Memory (100MB) | 165 MB | 1,800 MB | **11x** |

**Highlights:**
- **Zero-copy serialization** — 50-70% memory reduction in HTML output
- **Batch processing** — `parseBatch()` parallelizes across all CPU cores
- **Query speed dominance** — CSS selectors run in nanoseconds vs microseconds

See [complete benchmarks](https://github.com/bug-ops/scrape-rs#performance) comparing all platforms and competitors.

**Parsing & Selection (Servo browser engine):**
- [html5ever](https://crates.io/crates/html5ever) — Spec-compliant HTML5 parser
- [selectors](https://crates.io/crates/selectors) — CSS selector matching engine

**Streaming Parser (Cloudflare):**
- [lol_html](https://github.com/cloudflare/lol_html) — High-performance streaming HTML parser with an event-driven API

## Documentation

- [User guide](https://bug-ops.github.io/scrape-rs/)
- [Upgrading from 0.3 to 0.4](https://bug-ops.github.io/scrape-rs/migration/upgrading-to-0.4.html)

## Related packages

| Platform | Package |
|----------|---------|
| Rust | [`scrape-core`](https://crates.io/crates/scrape-core) |
| Python | [`fast-scrape`](https://pypi.org/project/fast-scrape) |
| WASM | [`@fast-scrape/wasm`](https://www.npmjs.com/package/@fast-scrape/wasm) |

## License

MIT OR Apache-2.0
