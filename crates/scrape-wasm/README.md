# @fast-scrape/wasm

[![npm](https://img.shields.io/npm/v/@fast-scrape/wasm)](https://www.npmjs.com/package/@fast-scrape/wasm)
[![Bundle Size](https://img.shields.io/bundlephobia/minzip/@fast-scrape/wasm)](https://bundlephobia.com/package/@fast-scrape/wasm)
[![TypeScript](https://img.shields.io/badge/TypeScript-Ready-blue)](https://www.typescriptlang.org/)
[![License](https://img.shields.io/npm/l/@fast-scrape/wasm)](../../LICENSE-MIT)

**Native-comparable** HTML parsing in the browser via WebAssembly. Achieves **1.5-2x faster** performance than DOMParser on large documents.

## Installation

```bash
npm install @fast-scrape/wasm
```

<details>
<summary>Other package managers</summary>

```bash
yarn add @fast-scrape/wasm
pnpm add @fast-scrape/wasm
bun add @fast-scrape/wasm
```

</details>

## Quick start

```typescript
import init, { Soup } from '@fast-scrape/wasm';

await init();  // Initialize WASM module (once)

const soup = new Soup("<html><body><div class='content'>Hello, World!</div></body></html>");
console.log(soup.find("div").text);  // Hello, World!
```

**Important:** Call `init()` once before using any other functions.

## Usage

<details open>
<summary><strong>Find elements</strong></summary>

```typescript
import init, { Soup } from '@fast-scrape/wasm';

await init();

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
<summary><strong>Selectors, text, bytes, and streaming</strong></summary>

```typescript
import init, { Soup, StreamingSoup } from '@fast-scrape/wasm';

await init();

const soup = new Soup('<ul> <li><a href="/a">Buy</a></li> <li>Help</li> </ul>');
console.log(soup.findAll('li:has(a)').length);              // 1
console.log(soup.getText({ separator: '|', strip: true })); // Buy|Help

const decoded = Soup.fromBytes(new Uint8Array([0x3c, 0x70, 0x3e, 0xcf]), { encoding: 'windows-1251' });
console.log(decoded.encoding?.name); // windows-1251

const stream = new StreamingSoup();
stream.onElement('a', el => el.setAttribute('rel', 'noopener'));
const chunks = [stream.write(new TextEncoder().encode('<a href=/x>L</a>')), stream.end()];
console.log(chunks.map(c => new TextDecoder().decode(c)).join('')); // <a href=/x rel="noopener">L</a>
```

In a long synchronous loop that creates many streams, yield between documents (for example `await new Promise(resolve => setTimeout(resolve))`), because handler scopes are held until the current job ends.

A handler's element is valid only inside the handler. The stream holds at most 64 MiB (`maxMemory`); at the limit it fails, or copies the rest through with
`passThroughOnMemoryLimit`. It matches start tags as written, not a parsed document, so combinators are rejected.
`onEndTag`, `onDoctype`, `onComment`, `onDocumentEnd` and `onPassThrough` handle end tags, the document and the switch
to pass-through. See the
[streaming guide](https://github.com/bug-ops/scrape-rs/blob/main/book/src/advanced/streaming.md).

</details>

<details>
<summary><strong>XML</strong></summary>

```typescript
import init, { Soup } from '@fast-scrape/wasm';

await init();

const feed = Soup.parseXml('<rss><item><media:title>a</media:title></item></rss>');
console.log(feed.find('item > media\\:title').text); // a
```

Names keep their case and selectors match them ignoring ASCII case. A prefix is part of the name and is escaped.

</details>

<details>
<summary><strong>Parse errors</strong></summary>

The `Soup` constructor throws when the document nests deeper than 512 elements, has a tag with more than 1024
attributes (`maxAttributes`), or needs more than 100000 extra nodes (`maxExtraNodes`). Empty input gives an
empty document.

```typescript
import init, { Soup } from '@fast-scrape/wasm';

await init();

try {
    new Soup('<div>'.repeat(1000));
} catch (error) {
    console.error(error);
}
```

</details>

<details>
<summary><strong>Bundlers</strong></summary>

**Vite:**

```typescript
import init, { Soup } from '@fast-scrape/wasm';
await init();  // Vite handles WASM automatically
```

**Webpack 5:**

```javascript
// webpack.config.js
module.exports = {
    experiments: { asyncWebAssembly: true },
};
```

</details>

<details>
<summary><strong>CDN usage</strong></summary>

```html
<script type="module">
import init, { Soup } from 'https://esm.sh/@fast-scrape/wasm';

await init();
const soup = new Soup('<div>Hello</div>');
console.log(soup.find('div').text);
</script>
```

</details>

<details>
<summary><strong>TypeScript</strong></summary>

```typescript
import init, { Soup, Tag } from '@fast-scrape/wasm';

await init();

function extractLinks(soup: Soup): string[] {
    return soup.select("a[href]").map(a => a.attr("href") ?? "");
}
```

</details>

## Performance

Native-speed parsing in browsers:

<details open>
<summary><strong>Browser performance vs native DOMParser</strong></summary>

| Operation | @fast-scrape/wasm | Native DOMParser | Notes |
|-----------|------------------|------------------|-------|
| Parse 100KB HTML | **2.1 ms** | 3.2 ms | 1.5x faster |
| find(".class") | **0.3 µs** | N/A | CSS selector optimization |
| find("#id") | **0.2 µs** | N/A | ID selector optimization |
| Memory (100KB doc) | **8.4 MB** | 12.2 MB | 30% more efficient |

**Key advantages:**
- Compiled Rust guarantees memory safety
- CSS selectors run in nanoseconds
- 50-70% memory reduction via zero-copy serialization

</details>

## Bundle size

The `.wasm` file, including the streaming parser, the XML parser and the decoders for every encoding:

| Build | Size |
|-------|------|
| Gzip | about **570 KB** |
| Uncompressed | about 1.35 MB |

**Tip:** Zero-copy serialization provides 50-70% memory savings in HTML extraction.

## Browser support

| Browser | Version |
|---------|---------|
| Chrome | 75+ |
| Firefox | 79+ |
| Safari | 15+ |
| Edge | 79+ |

## Built on Servo and Cloudflare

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
| Node.js | [`@fast-scrape/node`](https://www.npmjs.com/package/@fast-scrape/node) |

## License

MIT OR Apache-2.0
