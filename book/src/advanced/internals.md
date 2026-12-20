# Inside the Document

You can use scrape-rs for years without opening the hood. This chapter is for the moments when you want to know why something behaves as it does, or when you need the low-level Rust API: walking nodes by ID, understanding the document lifecycle, and building a tree by hand. The types here are Rust-only; Python, Node.js, and WebAssembly expose only `Soup` and `Tag`.

## Prerequisites

- [Core Concepts](../getting-started/concepts.md) and [Navigating the Tree](../basics/navigating.md).

## An arena of nodes

A parsed document stores every node, element, text, or comment, in one contiguous vector, the **arena**. A node does not own its children. It stores small integer handles to its parent, first and last child, and previous and next sibling. Those handles are `NodeId` values.

Why this matters to you:

- Walking the tree follows indexes, not pointers, so a whole document is one allocation pattern and cache-friendly traversal comes for free.
- There is no reference counting or `RefCell` anywhere in the tree.
- A `NodeId` is cheap to copy and compare, but it is only meaningful together with the document that produced it.
- A `Tag` is exactly a `(&Document, NodeId)` pair, which is why it is `Copy`.

The arena is also why a document is read-only: once built, nodes are never moved or removed.

## Reach the document from a `Soup`

`Soup::document()` returns the underlying `Document`. With it you can walk nodes without `Tag`:

```rust
use scrape_core::{Document, NodeId, NodeKind, Soup};

fn outline(doc: &Document, id: NodeId, depth: usize, out: &mut String) {
    let Some(node) = doc.get(id) else { return };
    let label = match node.kind() {
        NodeKind::Element { name, .. } => format!("<{name}>"),
        NodeKind::Text { content } => format!("{content:?}"),
        NodeKind::Comment { content } => format!("<!--{content}-->"),
    };
    out.push_str(&format!("{}{label}\n", "  ".repeat(depth)));
    for child in doc.children(id) {
        outline(doc, child, depth + 1, out);
    }
}

let soup = Soup::parse("<div id=a><p>Hi</p></div>");
let doc = soup.document();

let mut text = String::new();
outline(doc, doc.root().expect("a root"), 0, &mut text);

assert_eq!(
    text,
    "<html>\n  <head>\n  <body>\n    <div>\n      <p>\n        \"Hi\"\n"
);
```

`Document::children` yields **all** node kinds, including text. This is different from `Tag::children`, which yields elements only. The document API also offers `parent`, `first_child`, `last_child`, `next_sibling`, `prev_sibling`, `ancestors`, `descendants`, and `siblings`, all taking a `NodeId`.

Convert between the two levels with `Tag::node_id()` and `Tag::new(doc, id)`:

```rust
use scrape_core::{Soup, Tag};

let soup = Soup::parse("<ul><li>a</li><li>b</li></ul>");
let li = soup.find("li")?.expect("a list item");

let id = li.node_id();
let again = Tag::new(soup.document(), id);
assert_eq!(li, again);
assert_eq!(soup.document().next_sibling(id).is_some(), true);
# Ok::<(), scrape_core::Error>(())
```

## The ID and class index

When a document is finished, an index of `id` values and class names is built once. It lets lookups such as `#main` skip scanning the tree:

```rust
use scrape_core::Soup;

let soup = Soup::parse(r#"<div id="main" class="box wide"><p class="box">x</p></div>"#);
let index = soup.document().index();

assert!(index.get_by_id("main").is_some());
assert!(index.get_by_id("missing").is_none());
assert_eq!(index.get_by_class("box").len(), 2);
```

You rarely call the index yourself; `find("#main")` and `find(".box")` use it for you.

## The lifecycle: Building, Queryable, Sealed

A document passes through three states, each a distinct type:

```text
Building --build()--> Queryable --seal()--> Sealed
```

| State | You can | You cannot |
|-------|---------|------------|
| `Building` | create and attach nodes | query or look up by index |
| `Queryable` (the public `Document` alias) | query, navigate | modify |
| `Sealed` | everything `Queryable` allows | ever modify again, by contract |

The parser drives a document through `Building` and hands you a `Queryable` one. The compiler enforces the order: mutating methods exist only on `DocumentImpl<Building>`, so code that tries to edit a parsed document does not compile.

```rust,compile_fail
use std::collections::HashMap;

use scrape_core::Document;

let mut doc = Document::default();
doc.create_element("div", HashMap::new()); // error: no such method on a Queryable document
```

You can build a tree by hand when you generate documents rather than parse them:

```rust
use std::collections::HashMap;

use scrape_core::{Building, DocumentImpl, query};

let mut doc = DocumentImpl::<Building>::new();

let mut attrs = HashMap::new();
attrs.insert("id".to_string(), "top".to_string());
let root = doc.create_element("div", attrs);
let text = doc.create_text("hello");

doc.append_child(root, text);
doc.set_root(root);

let doc = doc.build(); // Building -> Queryable: the id/class index is built here
let found = query::find(&doc, "#top")?.expect("the div");
assert_eq!(doc.children(found).count(), 1);

let _sealed = doc.seal(); // Queryable -> Sealed: no further change possible
# Ok::<(), scrape_core::QueryError>(())
```

`query::find` and `query::find_all` operate on a `&Document` and return `NodeId`s, which is the layer `Soup` and `Tag` are built on. Mutators on a `Building` document are low-level: they do not verify that a tree stays well-formed (for example, they do not prevent cycles), so treat hand-built trees with care.

## Low-level parsing

`Soup::parse` calls a sealed `Parser` trait implemented by `Html5everParser`. Calling it directly differs in one respect: empty input is an error instead of an empty document.

```rust
use scrape_core::{Html5everParser, ParseError, Parser};

let document = Html5everParser.parse("<p>hi</p>")?;
assert!(document.root().is_some());

assert!(matches!(Html5everParser.parse("  "), Err(ParseError::EmptyInput)));
# Ok::<(), scrape_core::ParseError>(())
```

`Parser` is sealed: you cannot implement it for your own types, which keeps parsing behavior identical everywhere. The parser is html5ever driven by a custom tree builder that writes nodes straight into the arena, with no intermediate `Rc<RefCell<..>>` tree.

## `<template>` contents

The children of a `<template>` element are not part of the live tree: selectors and `text()` do not reach them, as in a browser. They are kept aside and **are** included when you serialize, so `to_html()` and `inner_html()` still show them:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<template><p>x</p></template><p>y</p>");

assert_eq!(soup.find_all("p")?.len(), 1);          // only the live <p>
assert!(soup.to_html().contains("<p>x</p>"));      // but the template content is serialized
# Ok::<(), scrape_core::Error>(())
```

## What's Next

With the structure in mind, [Performance Tuning](performance.md) turns it into practical advice for fast, lean scraping.
