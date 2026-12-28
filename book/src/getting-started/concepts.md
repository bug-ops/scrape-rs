# Core Concepts

Five ideas explain almost everything scrape-rs does: the document tree, the `Soup`, the `Tag`, the selector, and the difference between "no match" and "invalid". Learn them once and every later chapter reads easily.

## The document tree

HTML is text, but scrape-rs works with a tree. Parsing this input:

```html
<div class="box"><h1>Title</h1><p>Body</p></div>
```

produces a tree that a browser would also build, including the elements the input leaves out:

```text
html
├── head
└── body
    └── div.box
        ├── h1
        │   └── "Title"
        └── p
            └── "Body"
```

Three kinds of nodes exist: **elements** (`div`, `p`), **text** (`"Title"`), and **comments**. Comments are dropped unless you ask for them in the [configuration](../intermediate/configuration.md). You mostly work with elements; text appears when you ask an element for its `text`.

Two details surprise newcomers:

- The parser repairs the input the way a browser does. A fragment such as `<p>hi` gets `<html>`, `<head>`, and `<body>` around it, and `<p>a<p>b` becomes two paragraphs.
- Text made only of whitespace, such as the newline between `</li>` and `<li>`, is dropped by default. Text is therefore not padded with indentation, but it is also not separated: `<b>a</b> <i>b</i>` has the text `ab`. [Extracting Text and Attributes](../basics/extracting.md) shows how to handle this.

## Soup: the parsed document

`Soup` owns the whole tree. You create it from a string and ask it questions. It is **read-only** after parsing: there are no methods to append, remove, or edit nodes.

| Language | Create a `Soup` |
|----------|-----------------|
| Rust | `Soup::parse(html)` |
| Python | `Soup(html)` |
| Node.js, WebAssembly | `new Soup(html)` |

`Soup` is safe to share between threads in Rust, and the Python and Node.js wrappers keep it alive for as long as any `Tag` points into it.

## Tag: one element

Every query returns `Tag` values. A `Tag` is a lightweight handle to one element: it stores a reference to the document and the position of the node, not a copy of the element.

```rust
use scrape_core::Soup;

let soup = Soup::parse("<p class='intro'>Hello</p>");
let p = soup.find("p")?.expect("a paragraph");

let copy = p; // Tag is Copy: copying a handle is free
assert_eq!(p.name(), Some("p"));
assert_eq!(copy.text(), "Hello");
assert!(p.has_class("intro"));
# Ok::<(), scrape_core::Error>(())
```

In Rust a `Tag<'a>` borrows from its `Soup`, so the compiler rejects any use of a `Tag` after the `Soup` is dropped. In Python, Node.js, and WebAssembly the `Tag` holds a shared reference to the document, so it stays valid on its own.

## Selectors

A selector is a CSS pattern that picks elements: `div`, `.price`, `#main`, `a[href]`, `ul > li`. If you have written a stylesheet, you already know the syntax. scrape-rs accepts a large, well-defined subset of CSS selectors; [CSS Selector Support](../intermediate/selectors.md) lists exactly which, and what is rejected.

Selectors are matched against **tag names** case-insensitively and against **class and ID values** case-sensitively, as in HTML.

## "Nothing found" is not an error

This is the most important rule of the API:

| Situation | Result |
|-----------|--------|
| The selector is valid and matches something | the element(s) |
| The selector is valid and matches nothing | `None` / `null` / `undefined`, or an empty list |
| The selector is not valid CSS | an error: `QueryError` in Rust, `ValueError` in Python, `Error` in JavaScript |

```rust
use scrape_core::Soup;

let soup = Soup::parse("<div>Hello</div>");

assert!(soup.find(".missing")?.is_none()); // valid, no match
assert!(soup.find("div[").is_err());       // invalid selector
# Ok::<(), scrape_core::Error>(())
```

Because the two cases are separate, a typo in a selector never silently looks like "the page has no data".

## Scoped queries

`find` and `find_all` exist on both `Soup` and `Tag`. On a `Soup` they search the whole document; on a `Tag` they search only the **descendants** of that element (the element itself is excluded):

```rust
use scrape_core::Soup;

let soup = Soup::parse("<div id='a'><b>1</b></div><div id='b'><b>2</b></div>");

let second = soup.find("#b")?.expect("div b");
let bold = second.find_all("b")?;
assert_eq!(bold.len(), 1);
assert_eq!(bold[0].text(), "2");
# Ok::<(), scrape_core::Error>(())
```

## Two ways to parse

| Parser | Builds a tree | Memory | Use it when |
|--------|---------------|--------|-------------|
| `Soup` (DOM) | Yes | Grows with the document | You query, navigate, or read a page more than once (almost always) |
| `StreamingSoup` | No | Small; grows with open elements, capped at 64 MiB | You process a huge document in one pass or rewrite HTML |

Start with `Soup`. The [streaming chapter](../advanced/streaming.md) explains when the other one pays off.

## What's Next

Time to use these ideas on real input: [Parsing HTML](../basics/parsing.md) shows every way to create a `Soup` and what happens with empty or broken input.
