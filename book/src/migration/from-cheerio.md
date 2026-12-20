# From Cheerio (Node.js)

Cheerio gives you a jQuery-like `$` that wraps a **collection** of elements and applies each call to the whole collection. `@fast-scrape/node` has no `$` and no collections: queries return a single `Tag` or a plain array of `Tag` objects, and you loop with ordinary JavaScript. The code below was checked against Cheerio 1.2 and `@fast-scrape/node` 0.3.

## Prerequisites

- [Migration Overview](overview.md) and the [Node.js guide](../bindings/nodejs.md).

## Concept map

| Cheerio | scrape-rs |
|---------|-----------|
| `const $ = cheerio.load(html)` | `const soup = new Soup(html)` |
| `$('li.product')` | `soup.findAll('li.product')` (array of `Tag`) |
| `$('li.product').first()` | `soup.find('li.product')` (a `Tag` or `null`) |
| `$('li').eq(1)` | `soup.findAll('li')[1]` |
| `$('li').length` | `soup.findAll('li').length` |
| `el.text()` | `tag.text` |
| `el.html()` | `tag.innerHTML` |
| `$.html(el)` | `tag.outerHTML` |
| `el.attr('href')` | `tag.get('href')` or `tag.attr('href')` |
| `el.attr()` (all attributes) | `tag.attrs` |
| `el.hasClass('x')` | `tag.hasClass('x')` |
| `el.find('a')` | `tag.find('a')` (first) or `tag.findAll('a')` |
| `el.children()` | `tag.children` |
| `el.parent()` | `tag.parent` |
| `el.next()`, `el.prev()` | `tag.nextSibling`, `tag.prevSibling` |
| `el.nextAll()`, `el.prevAll()` | `tag.nextSiblings`, `tag.prevSiblings` |
| `el.closest('ul')` | `tag.closest('ul')` |
| `el.each((i, e) => ...)` | `for (const tag of tags)` or `tags.forEach(...)` |
| `el.map((i, e) => ...).get()` | `tags.map(tag => ...)` |

## Side by side

**Cheerio**

```javascript
import * as cheerio from 'cheerio';

const $ = cheerio.load(html);
$('li.product').each((i, el) => {
  const a = $(el).find('a');
  console.log(a.text(), a.attr('href'), $(el).attr('data-id'));
});
```

**scrape-rs**

```javascript
import { Soup } from '@fast-scrape/node';

const soup = new Soup(html);
for (const li of soup.findAll('li.product')) {
  const a = li.find('a');
  console.log(a?.text, a?.get('href'), li.get('data-id'));
}
```

With `html` holding `<li class="product" data-id="1"><a href="/widget">Widget</a></li>`, both print `Widget /widget 1`.

## Things that behave differently

### One element at a time

In Cheerio, `$('a').text()` joins the text of **every** matched element, and `$('a').attr('href')` reads only the first. scrape-rs never does that implicitly. Say what you want:

```javascript
const links = soup.findAll('a');

const allText = links.map(a => a.text).join('');   // like $('a').text()
const firstHref = links[0]?.get('href');           // like $('a').attr('href')
const hrefs = soup.selectAttr('a', 'href');        // like $('a').map(...).get()
```

### Empty results

Cheerio returns an empty collection for no match, and chained calls on it quietly return `undefined` or `''`. scrape-rs returns `null` from `find`, so use optional chaining:

```javascript
const price = soup.find('.price')?.text ?? 'n/a';
```

A missing attribute is `null` in `@fast-scrape/node` (Cheerio returns `undefined`). Use `== null` or `??` to cover both.

### Whitespace

Cheerio keeps whitespace-only text, so `<a>Widget</a> <span>$19.99</span>` has the text `Widget $19.99`. scrape-rs drops it by default and returns `Widget$19.99`. Rebuild the separator with `textNodes`, or keep the whitespace in the [configuration](../intermediate/configuration.md):

```javascript
const li = new Soup('<li><a>Widget</a> <span>$19.99</span></li>').find('li');

console.log(li.text);                 // Widget$19.99
console.log(li.textNodes.join(' '));  // Widget $19.99

const kept = new Soup('<li><a>Widget</a> <span>$19.99</span></li>', { preserveWhitespace: true });
console.log(kept.find('li').text);    // Widget $19.99
```

### Selector extensions

Cheerio supports jQuery-style extras through `css-select`. These are not CSS and are rejected by scrape-rs with an `InvalidArg` error:

| Cheerio | Replace with |
|---------|--------------|
| `a:contains("Gadget")` | `findAll('a').filter(a => a.text.includes('Gadget'))` |
| `li:eq(1)`, `li:first`, `li:last` | `findAll('li')[1]`, `find('li')`, `findAll('li').at(-1)` |
| `:has(...)`, `:is(...)` | Find candidates, then test each with `find` |

Plain CSS positional selectors such as `li:first-child` and `li:last-child` work. `:nth-child(n)` is currently unreliable (see [CSS Selector Support](../intermediate/selectors.md)), so index `children` instead.

### Identity

Every property access returns a new `Tag` wrapper, so `soup.find('li') === soup.find('li')` is `false`. Cheerio's `$('li')[0] === $('li')[0]` is `true`. Compare `get('id')` or another attribute instead.

## Not supported

- **Mutation**: `.append()`, `.remove()`, `.attr(name, value)`, `.addClass()`, `.text(newText)`. The tree is read-only.
- **`$.xml()` and XML mode.** HTML only.
- **Loading from a URL or stream.** Fetch the text with `fetch` or `fs`, then `new Soup(text)` or `Soup.fromFile(path)`.
- **Plugins and custom `$` methods.**

## What you gain

- A native Rust parser instead of `parse5` and `css-select`, with TypeScript types included.
- [`parseBatch`](../advanced/batch.md) for parsing many documents on all cores.
- The same API in Python, Rust, and the browser ([WebAssembly](../bindings/wasm.md)).

## What's Next

Continue to the [Reference](../reference/feature-flags.md) for feature flags, CLI options, and the selector table.
