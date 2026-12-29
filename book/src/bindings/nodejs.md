# Node.js

`@fast-scrape/node` exposes the Rust core to Node.js through a native addon built with napi-rs. The API uses camelCase names, `null` for absence, and ordinary `Error` objects. This chapter is the one-page tour, including TypeScript.

## Install and import

```bash
npm install @fast-scrape/node
```

```javascript
// ES modules
import { Soup, CompiledSelector, parseBatch, version } from '@fast-scrape/node';

// CommonJS
const { Soup } = require('@fast-scrape/node');

console.log(version()); // 0.3.0
```

The package ships prebuilt binaries for Linux (x86_64 and aarch64, glibc and musl), macOS (x86_64, aarch64), and Windows (x86_64, arm64), plus TypeScript declarations. Node.js 22 or later is declared; CI tests 22, 24, and 26.

## A complete example

```javascript
import { Soup } from '@fast-scrape/node';

const html = `
<ul class="products">
  <li class="product" data-id="1"><a href="/widget">Widget</a><span class="price">$19.99</span></li>
  <li class="product" data-id="2"><a href="/gadget">Gadget</a><span class="price">$24.50</span></li>
</ul>`;

const soup = new Soup(html);

const products = soup.findAll('li.product').map(item => ({
  id: item.get('data-id'),
  name: item.find('a')?.text,
  url: item.find('a')?.get('href'),
  price: item.find('.price')?.text,
}));

console.log(products);
// [ { id: '1', name: 'Widget', url: '/widget', price: '$19.99' }, ... ]
```

## Properties versus methods

| `Soup` | Kind | `Tag` | Kind |
|--------|------|-------|------|
| `root`, `title`, `text`, `length` | getter | `name`, `text`, `innerHTML`, `outerHTML`, `attrs`, `classes`, `length` | getter |
| `find`, `findAll`, `select` | method | `parent`, `children`, `nextSibling`, `prevSibling` | getter |
| `findCompiled`, `selectCompiled` | method | `descendants`, `ancestors`, `parents`, `siblings`, `nextSiblings`, `prevSiblings`, `textNodes` | getter |
| `selectText`, `selectAttr`, `toHtml()`, `getText(options?)` | method | `get(name)`, `attr(name)`, `hasAttr(name)`, `hasClass(name)`, `closest(sel)`, `matches(sel)`, `matchesCompiled(sel)`, `equals(other)` | method |
| `Soup.fromFile(path, config?)`, `Soup.parseFragment(html, context?, config?)`, `Soup.fromBytes(data, options?, config?)`, `Soup.parseFragmentBytes(data, options?, context?, config?)`, `Soup.parseXml(xml, config?)` | static method | `find`, `findAll`, `select`, `selectText`, `selectAttr`, `getText`, `childrenByName`, `childrenByClass` | method |
| `encoding` | getter | | |

`innerHTML` and `outerHTML` use the browser spelling, with capital `HTML`. `get` and `attr` are the same method, so you can use either.

## Absence is `null`

A missing element or attribute is `null` (WebAssembly uses `undefined`). Optional chaining makes this comfortable:

```javascript
const price = soup.find('.price')?.text ?? 'n/a';
const hrefs = soup.selectAttr('a', 'href'); // [ '/x', null, '/z' ]: one slot per match
```

## Errors

Errors are plain `Error` objects with a napi `code`:

```javascript
try {
  soup.find('li:hover');
} catch (error) {
  console.log(error.code);    // 'InvalidArg'
  console.log(error.message); // 'invalid selector at line 1, column 4: unsupported pseudo-class or pseudo-element'
}
```

| Situation | Error |
|-----------|-------|
| Invalid selector | code `InvalidArg` |
| Too deeply nested, or malformed in strict mode | code `InvalidArg` |
| HTML tag over `maxAttributes`, or more than `maxExtraNodes` extra nodes | code `InvalidArg` |
| File cannot be read (`Soup.fromFile`) | code `GenericFailure`, message starts `I/O error:` |
| `parseBatch` failure | code `InvalidArg`, message `document N: ...` |
| Argument of the wrong type, or a numeric option that is not an integer from 0 to 4294967295 | thrown before anything is parsed |

## Configuration

Pass a plain object. Every field is optional and unknown keys are ignored:

```javascript
const soup = new Soup(html, {
  maxDepth: 64,
  strictMode: false,
  preserveWhitespace: true,
  includeComments: false,
  maxAttributes: 256,
  maxExtraNodes: 10_000,
});
```

`Soup.fromFile(path, config)` and `Soup.parseFragment(html, context, config)` accept the same object, and so does `parseBatch(documents, config)`.

## TypeScript

Types come with the package; no `@types` install is needed:

```typescript
import { Soup, Tag, SoupConfig } from '@fast-scrape/node';

const config: SoupConfig = { maxDepth: 128 };

function links(soup: Soup): string[] {
  return soup.findAll('a[href]').map((a: Tag) => a.get('href') ?? '');
}
```

Selection methods return `Tag | null`, and `selectAttr` returns `(string | null | undefined)[]`.

## Batches

```javascript
import { parseBatch } from '@fast-scrape/node';

const soups = parseBatch(pages, { maxDepth: 64 }); // parsed in parallel on all cores
```

The thread count follows Rayon's global pool; set `RAYON_NUM_THREADS` to limit it. See [Batch and Parallel Parsing](../advanced/batch.md).

## Async parsing

`Soup.parseAsync`, `Soup.fromFileAsync`, and `parseBatchAsync` return promises and keep the event loop free. Each accepts an optional `AbortSignal`, which cancels only a parse that is still queued: a started parse completes and resolves, so `AbortSignal.timeout` does not bound parse time. See [Batch and Parallel Parsing](../advanced/batch.md#nodejs-without-blocking-the-event-loop).

```javascript
const controller = new AbortController();
const soup = await Soup.parseAsync(html, undefined, controller.signal);
```

## Bytes, XML and streaming

`Soup.fromBytes(buffer, options?, config?)` detects the encoding and `soup.encoding` reports it; see [Parse bytes](../basics/parsing.md#parse-bytes). `Soup.parseFragmentBytes` does the same for a fragment and `parseBatchBytes` for many documents, each decided on its own.

```javascript
import { Soup, parseBatchBytes } from '@fast-scrape/node';

const bytes = Buffer.from([0x3c, 0x74, 0x64, 0x3e, 0xcf]); // <td> and one windows-1251 letter
const cell = Soup.parseFragmentBytes(bytes, { encoding: 'windows-1251' }, 'tr');
const soups = parseBatchBytes([bytes, bytes], { encoding: 'windows-1251' });
```

`Soup.parseXml(xml, config?)` reads [XML](../basics/parsing.md#parse-xml) with the names kept as written. `StreamingSoup` rewrites or scans HTML chunk by chunk; see [Streaming Parser](../advanced/streaming.md#python-nodejs-and-webassembly).

## Things to know

- **`Tag` identity.** Every getter creates a new wrapper, so `soup.find('li') === soup.find('li')` is `false`. Use `a.equals(b)` to ask whether two wrappers are the same element.
- **No `compileSelector` function.** Compile with `CompiledSelector.compile(sel)`.
- **Not available:** `explain`, tree modification, and end-tag handlers in streaming.

## What's Next

The browser build has a few extra rules; read the [WebAssembly guide](wasm.md) next.
