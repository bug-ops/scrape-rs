# Quick Start

In about five minutes you will parse a page, find an element, read its text, and collect a list of products. Every step shows Rust, Python, Node.js, and WebAssembly side by side, so you can follow along in your language.

## Prerequisites

- scrape-rs [installed](installation.md) for your language.

## The page you will scrape

All examples in this chapter use a tiny shop page:

```html
<html><head><title>Gadget Shop</title></head><body>
<h1>Gadget Shop</h1>
<ul class="products">
<li class="product" data-id="1"><a href="/widget">Widget</a><span class="price">$19.99</span></li>
<li class="product" data-id="2"><a href="/gadget">Gadget</a><span class="price">$24.50</span></li>
</ul>
</body></html>
```

In the code below, `HTML` (or `html`) stands for that string.

## Step 1: parse and find one element

`Soup` is the parsed document. `find` takes a CSS selector and returns the first match, or nothing when there is none.

**Rust**

```rust
use scrape_core::Soup;
# const HTML: &str = r#"<html><head><title>Gadget Shop</title></head><body>
# <h1>Gadget Shop</h1>
# <ul class="products">
# <li class="product" data-id="1"><a href="/widget">Widget</a><span class="price">$19.99</span></li>
# <li class="product" data-id="2"><a href="/gadget">Gadget</a><span class="price">$24.50</span></li>
# </ul>
# </body></html>"#;

let soup = Soup::parse(HTML);
let heading = soup.find("h1")?.expect("the page has an h1");
assert_eq!(heading.text(), "Gadget Shop");
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
from scrape_rs import Soup

soup = Soup(html)
heading = soup.find("h1")
print(heading.text)  # Gadget Shop
```

**Node.js**

```javascript
import { Soup } from '@fast-scrape/node';

const soup = new Soup(html);
const heading = soup.find('h1');
console.log(heading.text); // Gadget Shop
```

**WebAssembly**

```javascript
import init, { Soup } from '@fast-scrape/wasm';

await init(); // once, before anything else
const soup = new Soup(html);
console.log(soup.find('h1').text); // Gadget Shop
```

Rust returns `Result<Option<Tag>>`: the `?` handles an invalid selector, and the `Option` handles "no match". The other languages return `None`/`null`/`undefined` for no match and raise an error for an invalid selector. [Selecting Elements](../basics/selecting.md) explains the difference.

## Step 2: find every match

`find_all` (`findAll` in JavaScript) returns every match in document order. `select` is an alias.

**Rust**

```rust
use scrape_core::Soup;
# const HTML: &str = r#"<ul class="products"><li class="product">Widget</li><li class="product">Gadget</li></ul>"#;

let soup = Soup::parse(HTML);
let products = soup.find_all("li.product")?;
assert_eq!(products.len(), 2);
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
products = soup.find_all("li.product")
print(len(products))  # 2
```

**Node.js and WebAssembly**

```javascript
const products = soup.findAll('li.product');
console.log(products.length); // 2
```

## Step 3: read text and attributes

`text` gives the text inside an element. `get` reads an attribute and returns nothing when it is missing.

**Rust**

```rust
use scrape_core::Soup;
# const HTML: &str = r#"<li class="product" data-id="1"><a href="/widget">Widget</a><span class="price">$19.99</span></li>"#;

let soup = Soup::parse(HTML);
let item = soup.find("li.product")?.expect("a product");
let link = item.find("a")?.expect("a link");

assert_eq!(link.text(), "Widget");
assert_eq!(link.get("href"), Some("/widget"));
assert_eq!(item.get("data-id"), Some("1"));
assert_eq!(item.get("missing"), None);
# Ok::<(), scrape_core::Error>(())
```

**Python**

```python
item = soup.find("li.product")
link = item.find("a")
print(link.text)           # Widget
print(link.get("href"))    # /widget
print(item["data-id"])     # 1
print(item.get("missing")) # None
```

**Node.js and WebAssembly**

```javascript
const item = soup.find('li.product');
const link = item.find('a');
console.log(link.text);           // Widget
console.log(link.get('href'));    // /widget
console.log(item.get('data-id')); // 1
console.log(item.get('missing')); // null in Node.js, undefined in WebAssembly
```

Calling `find` on a `Tag` searches only inside that element.

## Step 4: collect a list

Loop over the products and build one record per item. `select_text` and `select_attr` are shortcuts when you need only one field.

**Rust**

```rust
use scrape_core::Soup;
# const HTML: &str = r#"<ul class="products">
# <li class="product" data-id="1"><a href="/widget">Widget</a><span class="price">$19.99</span></li>
# <li class="product" data-id="2"><a href="/gadget">Gadget</a><span class="price">$24.50</span></li>
# </ul>"#;

fn main() -> Result<(), scrape_core::Error> {
    let soup = Soup::parse(HTML);

    for item in soup.find_all("li.product")? {
        let name = item.find("a")?.map(|a| a.text()).unwrap_or_default();
        let price = item.find(".price")?.map(|p| p.text()).unwrap_or_default();
        println!("{name}: {price}");
    }

    let links = soup.select_attr("li.product a", "href")?;
    assert_eq!(links, [Some("/widget".to_string()), Some("/gadget".to_string())]);
    Ok(())
}
```

Output:

```text
Widget: $19.99
Gadget: $24.50
```

**Python**

```python
for item in soup.find_all("li.product"):
    print(f'{item.find("a").text}: {item.find(".price").text}')

print(soup.select_attr("li.product a", "href"))  # ['/widget', '/gadget']
```

**Node.js and WebAssembly**

```javascript
for (const item of soup.findAll('li.product')) {
  console.log(`${item.find('a').text}: ${item.find('.price').text}`);
}

console.log(soup.selectAttr('li.product a', 'href')); // [ '/widget', '/gadget' ]
```

## The same job from the command line

The `scrape` tool does the same extraction without writing code. Save the page as `shop.html`:

```bash
scrape -a href 'li.product a' shop.html
# /widget
# /gadget

scrape -o json -s name='li.product a' -s price='.price' shop.html
```

The [command-line chapter](../advanced/cli.md) covers every option.

## What's Next

Continue with [Core Concepts](concepts.md) to learn what a `Soup`, a `Tag`, and a selector are, and why the API behaves the way it does.
