# CSS Selector Support

scrape-rs does not implement CSS selectors from scratch. It uses the `selectors` crate from Servo, the engine behind Firefox's CSS, with `:has()`, `:is()`, `:where()`, `of S`, the static form states, and one extension of its own switched on. This chapter tells you what that means in practice: which selectors work, how matching treats case, and what is rejected. A condensed table is in the [Selector Support Table](../reference/selector-support.md).

## Prerequisites

- [Selecting Elements](../basics/selecting.md).

## Supported grammar

| Category | Syntax | Example |
|----------|--------|---------|
| Type | `name` | `div` |
| Universal | `*` | `div > *` |
| Class | `.name` | `.item` |
| ID | `#name` | `#main` |
| Attribute | `[a]`, `[a=v]`, `[a~=v]`, `[a\|=v]`, `[a^=v]`, `[a$=v]`, `[a*=v]` | `a[href^="https://"]` |
| Case-insensitive attribute value | `[a=v i]` | `[data-id="abc" i]` |
| Combinators | descendant (space), `>`, `+`, `~` | `ul > li + li` |
| Selector list | `a, b` | `h1, h2, h3` |
| Negation | `:not(...)` | `a:not(.external)` |
| Relational | `:has(...)` | `div:has(> img)` |
| Matches any | `:is(...)`, `:where(...)` | `:is(h1, h2) a` |
| Form and UI state | `:checked`, `:selected`, `:disabled`, `:enabled`, `:required`, `:optional`, `:read-only` | `input:checked` |
| Language | `:lang(...)` | `p:lang(de)` |
| Text content (extension) | `:-scrape-contains("text")` | `a:-scrape-contains("Buy")` |
| Structure | `:first-child`, `:last-child`, `:only-child`, `:empty`, `:root`, `:scope` | `li:first-child` |
| Links | `:link`, `:any-link` | `a:link` |
| Counting | `:nth-child()`, `:nth-last-child()`, `:first-of-type`, `:last-of-type`, `:only-of-type`, `:nth-of-type()`, `:nth-last-of-type()`, `of S` | `li:nth-child(odd)` |

## How matching treats case

HTML is case-insensitive in some places and case-sensitive in others, and scrape-rs follows HTML:

| Part | Case rule | Example |
|------|-----------|---------|
| Tag names | insensitive | `DIV` matches `<div>` |
| Attribute names | insensitive | `[DATA-ID]` matches `data-id` |
| Attribute values | sensitive, unless you add `i` | `[data-id="abc" i]` matches `data-id="ABC"` |
| Class names and IDs | **sensitive** | `.NavBar` does not match `class="navbar"` |
| `type` and other HTML-defined attributes | insensitive, as in browsers | `input[type='TEXT']` matches `type="text"` |

```rust
use scrape_core::Soup;

let soup = Soup::parse(r#"<div class="NavBar" data-id="ABC"><input type="text"></div>"#);

assert!(soup.find("DIV")?.is_some());
assert!(soup.find("[DATA-ID='ABC']")?.is_some());
assert!(soup.find(".navbar")?.is_none());
assert!(soup.find(".NavBar")?.is_some());
assert!(soup.find("[data-id='abc']")?.is_none());
assert!(soup.find("[data-id='abc' i]")?.is_some());
# Ok::<(), scrape_core::Error>(())
```

In a document read with [`parse_xml`](../basics/parsing.md#parse-xml), names keep their case and selectors match them ignoring ASCII case. A prefixed name is escaped: `media\:title`.

## Attribute operators

```rust
use scrape_core::Soup;

let soup = Soup::parse(
    r#"<a href="https://example.com/docs" class="btn primary" hreflang="en-US">Docs</a>
       <img src="photo.png" alt="">"#,
);

let matches = |sel: &str| soup.find_all(sel).map(|v| v.len());

assert_eq!(matches("[href]")?, 1);                         // present
assert_eq!(matches("[hreflang='en-US']")?, 1);             // equals
assert_eq!(matches("[class~='primary']")?, 1);             // whitespace-separated word
assert_eq!(matches("[hreflang|='en']")?, 1);               // equals or starts with "en-"
assert_eq!(matches("[href^='https://']")?, 1);             // starts with
assert_eq!(matches("[src$='.png']")?, 1);                  // ends with
assert_eq!(matches("[href*='example']")?, 1);              // contains
assert_eq!(matches("img[alt='']")?, 1);                    // empty value
# Ok::<(), scrape_core::QueryError>(())
```

Always quote values that start with a digit or contain characters such as `/` or `.`. An unquoted value must be a valid CSS identifier.

## Combinators

```rust
use scrape_core::Soup;

let soup = Soup::parse(
    "<div><p>one</p><span>skip</span><p>two</p></div><p>outside</p>",
);
let texts = |sel: &str| -> Result<Vec<String>, scrape_core::QueryError> {
    Ok(soup.find_all(sel)?.iter().map(|t| t.text()).collect())
};

assert_eq!(texts("div p")?, ["one", "two"]);        // descendant
assert_eq!(texts("div > p")?, ["one", "two"]);      // direct child
assert_eq!(texts("span + p")?, ["two"]);            // immediately after a span
assert_eq!(texts("span ~ p")?, ["two"]);            // any later sibling after a span
assert_eq!(texts("p:not(div p)")?, ["outside"]);    // negation with a complex selector
# Ok::<(), scrape_core::QueryError>(())
```

## Structural pseudo-classes

```rust
use scrape_core::Soup;

let soup = Soup::parse("<ul><li>One</li><li>Two</li><li>Three</li></ul><p></p>");
let texts = |sel: &str| -> Result<Vec<String>, scrape_core::QueryError> {
    Ok(soup.find_all(sel)?.iter().map(|t| t.text()).collect())
};

assert_eq!(texts("li:first-child")?, ["One"]);
assert_eq!(texts("li:last-child")?, ["Three"]);
assert_eq!(texts("li:not(:first-child):not(:last-child)")?, ["Two"]);
assert_eq!(soup.find_all("p:empty")?.len(), 1);
assert_eq!(texts(":root")?, ["OneTwoThree"]); // :root is the <html> element
# Ok::<(), scrape_core::QueryError>(())
```

`:empty` matches elements with no element children and no text. A comment does not count as content. `:root` matches the `html` element.

### Counting

The counting pseudo-classes pick elements by their position among siblings:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<ul><li>One</li><li>Two</li><li>Three</li><li>Four</li></ul>");
let texts = |sel: &str| -> Result<Vec<String>, scrape_core::QueryError> {
    Ok(soup.find_all(sel)?.iter().map(|t| t.text()).collect())
};

assert_eq!(texts("li:nth-child(2)")?, ["Two"]);
assert_eq!(texts("li:nth-child(odd)")?, ["One", "Three"]);
assert_eq!(texts("li:nth-last-child(-n+2)")?, ["Three", "Four"]);
# Ok::<(), scrape_core::QueryError>(())
```

### `:scope`

In a query that starts from an element, `:scope` is that element, as in `querySelectorAll`. Use it to select direct children only:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<div><p>a</p><section><p>b</p></section></div>");
let div = soup.find("div")?.expect("a div");

assert_eq!(div.select_text("p")?, ["a", "b"]);
assert_eq!(div.select_text(":scope > p")?, ["a"]);
# Ok::<(), scrape_core::Error>(())
```

In a query over the whole document, `:scope` is the root element.

## Relational and logical pseudo-classes

`:has()` keeps an element that has a match relative to it. `:is()` and `:where()` accept any selector of a list; they differ only in specificity. `:nth-child(n of S)` counts only the siblings that match `S`.

```rust
use scrape_core::Soup;

let soup = Soup::parse(
    r#"<ul><li class="x">a</li><li>b</li><li class="x">c <a href="/c">link</a></li></ul>"#,
);
let texts = |sel: &str| -> Result<Vec<String>, scrape_core::QueryError> {
    Ok(soup.find_all(sel)?.iter().map(|t| t.text()).collect())
};

assert_eq!(texts("li:has(a)")?, ["c link"]);
assert_eq!(texts("li:has(+ li.x)")?, ["b"]);
assert_eq!(texts("li:nth-child(2 of .x)")?, ["c link"]);
assert_eq!(soup.find_all(":is(ul, ol) > li")?.len(), 3);
# Ok::<(), scrape_core::QueryError>(())
```

The lists inside these pseudo-classes are **strict**: one invalid item makes the whole selector invalid, so a typo never reads as "no match". `:has()` cannot be nested inside another `:has()`.

> **Note.** Within one query, combinators, counting pseudo-classes, `:has()` and `of S` do not walk the tree again for every element. What a query has found out is not kept for the next one: calling `Tag::find*`, `select*`, `matches` or `closest` on every element of a long list of siblings takes quadratic time with `+`, `~`, `:has()` or `:nth-child()`. `:-scrape-contains()` costs the number of nodes times their depth. Weigh that before accepting selectors from untrusted input.

## Form states and language

There is no browser and no user, so these pseudo-classes are decided from the **markup alone**, by the definitions of the HTML standard. They match HTML elements only, not SVG or MathML.

| Selector | Matches |
|----------|---------|
| `:checked` | Checkboxes and radios with `checked`, and `option[selected]` |
| `:selected` | `option[selected]` (an extension) |
| `:disabled` | Form controls, `optgroup`, `option`, and `fieldset` that are disabled, including by a disabled `optgroup` or `fieldset` (the first `legend` of a fieldset is exempt) |
| `:enabled` | The same element types when not disabled |
| `:required`, `:optional` | Form fields with and without an effective `required` |
| `:read-only` | Everything except writable inputs and textareas and editable (`contenteditable`) content |
| `:lang(de, "en-*")` | The nearest `lang` or `xml:lang`, with extended language-range matching. A `content-language` `meta` is ignored |

```rust
use scrape_core::Soup;

let soup = Soup::parse(
    r#"<input id="a" type="checkbox" checked><input id="b" disabled required><p lang="de-AT">x</p>"#,
);
let count = |sel: &str| soup.find_all(sel).map(|v| v.len());

assert_eq!(count("input:checked")?, 1);
assert_eq!(count("input:enabled")?, 1);
assert_eq!(count("input:required")?, 1);
assert_eq!(count("p:lang(de)")?, 1);
# Ok::<(), scrape_core::QueryError>(())
```

## Select by text: `:-scrape-contains()`

`:-scrape-contains("text")` is an extension, prefixed so that it cannot collide with CSS. It matches an element whose `text` contains the string. The match is case-sensitive, and the argument is exactly one quoted, non-empty string. Ancestors of a match contain the text too, so combine it with a type or class:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<div><a href=/a>Buy now</a><a href=/b>Help</a></div>");

assert_eq!(soup.select_attr(r#"a:-scrape-contains("Buy")"#, "href")?, [Some("/a".to_string())]);
# Ok::<(), scrape_core::QueryError>(())
```

Each candidate's text is collected to test it, so the cost grows with the number of nodes times the depth of the document.

## What is rejected

These are **not accepted**. Using one is an error (`InvalidSelector`), never a silent non-match:

| Rejected | Why |
|----------|-----|
| `::before`, `::after`, any pseudo-element | A parsed document has no rendered boxes |
| `:hover`, `:focus`, `:active`, `:visited` | They depend on a user |
| `:contains(...)`, `:eq(...)`, other jQuery or Cheerio extensions | Not supported; use `:-scrape-contains()` for text |
| Empty selector, unbalanced brackets, unknown syntax | Invalid CSS |
| More than 256 combinators in total in one selector string, counted over the whole list and its nested lists | Matching recurses once per combinator |

```rust
use scrape_core::{QueryError, Soup};

let soup = Soup::parse("<ul><li>x</li></ul>");

for bad in ["li:has(:has(a))", "li:is(a, ::x)", "li::before", "li:hover", "li:contains(x)", "ul >", ""] {
    assert!(matches!(soup.find(bad), Err(QueryError::InvalidSelector { .. })), "{bad}");
}
```

## Selector lists keep document order

A comma list returns elements in document order, each at most once, regardless of the order you wrote the parts in:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<h1>Title</h1><p>Body</p><h2>Sub</h2>");
let tags: Vec<String> = soup
    .find_all("h2, h1")?
    .iter()
    .filter_map(|t| t.name().map(str::to_owned))
    .collect();
assert_eq!(tags, ["h1", "h2"]);
# Ok::<(), scrape_core::Error>(())
```

## Attribute filters (Rust only)

Rust also offers `Filter`, a builder in the style of BeautifulSoup's keyword arguments. It is useful when the values come from variables and you would rather not build a selector string:

```rust
use scrape_core::{
    Soup, Tag,
    query::{Filter, find_by_filter},
};

let soup = Soup::parse(
    r#"<li class="item" data-id="1">A</li><li class="item" data-id="2">B</li><p class="item">C</p>"#,
);

let filter = Filter::new().tag("li").class("item").attr("data-id", "2");
let hits: Vec<Tag<'_>> = find_by_filter(soup.document(), &filter)
    .into_iter()
    .map(|id| Tag::new(soup.document(), id))
    .collect();

assert_eq!(hits.len(), 1);
assert_eq!(hits[0].text(), "B");
```

`Filter` methods are `tag`, `class` (call it again to require several classes), `id`, `has_attr`, and `attr`. All conditions must hold.

## What's Next

If you run the same selector many times, [Compiled Selectors](compiled-selectors.md) parses it once and also explains how specific it is.
