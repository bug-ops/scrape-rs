# WebAssembly

`@fast-scrape/wasm` compiles the Rust core to WebAssembly so that browsers, Deno, and edge runtimes can parse HTML and run CSS selectors with the same engine as the other languages. The API matches the Node.js package (camelCase, getters), with a few differences that come from the platform: you must initialize the module, absent values are `undefined`, and there is no file system.

## Install

```bash
npm install @fast-scrape/wasm
```

The package is an **ES module** (`"type": "module"`, no CommonJS entry) built with wasm-bindgen's `web` target.

## Initialize, then use

Loading and compiling the `.wasm` file is asynchronous, so call `init()` once and `await` it before creating any `Soup`:

```javascript
import init, { Soup } from '@fast-scrape/wasm';

await init(); // once per page or worker

const soup = new Soup('<div class="content">Hello, World!</div>');
console.log(soup.find('div.content').text); // Hello, World!
```

`init()` fetches `scrape_wasm_bg.wasm` from the URL next to the JavaScript glue file (`import.meta.url`). Calling it again returns the same instance.

### Where the `.wasm` file comes from

| Environment | What to do |
|-------------|------------|
| Vite, webpack 5 | Import from the package name. The package README documents that Vite needs no extra setup and that webpack 5 needs `experiments: { asyncWebAssembly: true }` |
| Plain browser module | Import the glue file by URL, as in the example below |
| Node.js, or any runtime where `fetch` cannot load the file | Read the bytes yourself and pass them to `init` |

Plain browser page with no bundler:

```html
<script type="module">
  import init, { Soup } from './node_modules/@fast-scrape/wasm/pkg/scrape_wasm.js';

  await init();
  console.log(new Soup('<h1>Hello WASM</h1>').find('h1').text);
</script>
```

Node.js or another runtime that cannot `fetch` a file URL:

```javascript
import { readFile } from 'node:fs/promises';
import init, { Soup } from '@fast-scrape/wasm';

const wasmUrl = new URL('./node_modules/@fast-scrape/wasm/pkg/scrape_wasm_bg.wasm', import.meta.url);
await init({ module_or_path: await readFile(wasmUrl) });
```

For Node.js programs you will normally prefer the native [`@fast-scrape/node`](nodejs.md) package, which is faster and needs no initialization.

## A complete example

```javascript
import init, { Soup } from '@fast-scrape/wasm';

await init();

const response = await fetch('/catalog.html');
const soup = new Soup(await response.text());

const products = soup.findAll('li.product').map(item => ({
  name: item.find('a')?.text,
  price: item.find('.price')?.text,
}));
console.log(products);
```

## What differs from Node.js

| Aspect | WebAssembly |
|--------|-------------|
| Initialization | `await init()` required |
| Absent value | `undefined` (Node.js uses `null`) |
| Files | No `fromFile`: fetch the text and pass it in |
| `parseBatch` | Sequential |
| Async parsing | None: no `parseAsync`, `fromFileAsync`, or `parseBatchAsync` |
| Binary data | `Uint8Array` where Node.js uses `Buffer` |
| `SoupConfig` | A class: `new SoupConfig()` and property setters |
| Module format | ES module only |

Everything else (`find`, `findAll`, `select`, `selectText`, `selectAttr`, `findCompiled`, navigation getters, `CompiledSelector.compile`) is spelled and behaves as in [Node.js](nodejs.md).

## Configuration

```javascript
import init, { Soup, SoupConfig } from '@fast-scrape/wasm';

await init();

const config = new SoupConfig();
config.maxDepth = 64;
config.preserveWhitespace = true;
config.maxAttributes = 256; // limits for untrusted input
config.maxExtraNodes = 10000;

const soup = new Soup('<p>kept</p>', config);
```

One `SoupConfig` serves any number of documents and batches:

```javascript
const a = new Soup('<p>a</p>', config);
const b = new Soup('<p>b</p>', config);
```

The setters check their values: a `maxDepth`, `maxAttributes` or `maxExtraNodes` that is not an integer from 0 to 4294967295 throws a `RangeError`, and a value of another type throws a `TypeError`.

## Errors

Failures are thrown as `Error` objects. An argument of the wrong type is a `TypeError`, and the module keeps working after it:

```javascript
try {
  soup.find('div[');
} catch (error) {
  console.log(error.message); // invalid selector at line 1, column 4: unexpected end of input
}

try {
  new Soup('<div>'.repeat(1000));
} catch (error) {
  console.log(error.message); // maximum nesting depth of 512 exceeded at line 1
}
```

## Bytes, XML and streaming

`Soup.parseFragmentBytes`, `parseBatchBytes` (sequential) and `Soup.parseXml(xml, config?)` work as in [Node.js](nodejs.md#bytes-xml-and-streaming), with `Uint8Array` in place of `Buffer`.

`Soup.fromBytes(new Uint8Array(await response.arrayBuffer()), { encoding })` decodes pages that are not UTF-8 ([Parse bytes](../basics/parsing.md#parse-bytes)), and `StreamingSoup` processes HTML chunk by chunk ([Streaming Parser](../advanced/streaming.md#python-nodejs-and-webassembly)). `getText({ separator, strip })` works as in Node.js.

## Parallelism and memory

WebAssembly in this package is single-threaded. To parse many documents on several cores, start one Web Worker per core, call `init()` in each, and split the documents between them.

Objects returned by the module live in WebAssembly memory. Modern runtimes release them automatically when the JavaScript object is garbage collected; you can also call `soup.free()` to release one at once, after which the object must not be used.

## Bundle size

The `.wasm` file is about 1.35 MB, about 570 KB with gzip; it includes the streaming parser, the XML parser and the decoders for every encoding.

## Browser support

The module is optimized with `wasm-opt` flags that enable bulk-memory and non-trapping float-to-int operations. In practice that means browsers that ship those WebAssembly features: Chrome 75 or later, Edge 79 or later, Firefox 79 or later, and Safari 15 or later. The package README quotes older minimums (Chrome 80, Firefox 75, Safari 13); if you support those versions, test them yourself.

## What's Next

To see every language side by side, continue with [API Parity Across Languages](parity.md).
