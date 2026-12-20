# CSS Selector Support

scrape-rs does not implement CSS selectors from scratch. It uses the `selectors` crate from Servo, the engine behind Firefox's CSS, with a deliberately small set of extensions switched on. This chapter tells you what that means in practice: which selectors work, how matching treats case, and what is rejected. A condensed table is in the [Selector Support Table](../reference/selector-support.md).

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
| Structure | `:first-child`, `:last-child`, `:only-child`, `:empty`, `:root` | `li:first-child` |
| Links | `:link`, `:any-link` | `a:link` |
| Counting | `:nth-child()`, `:nth-last-child()`, `:first-of-type`, `:last-of-type`, `:only-of-type`, `:nth-of-type()`, `:nth-last-of-type()` | see the warning below |

> **Warning: positional counting is currently unreliable.** `:nth-child(n)` for any `n` other than the first, `:nth-last-child(n)` other than the last, and the `*-of-type` family can return **wrong results** (in release builds) or **panic** (in debug builds) when several sibling elements are tested in one query. For example, `li:nth-child(2)` can match nothing and `li:nth-child(odd)` can match every item. `:first-child`, `:last-child`, `:only-child`, and `:empty` are not affected. Until this is fixed, pick elements by position in code, as shown in [Picking by position](#picking-by-position).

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

### Picking by position

To get "the second item" or "every odd row" reliably, select the parent's children and index them in code:

```rust
use scrape_core::Soup;

let soup = Soup::parse("<ul><li>One</li><li>Two</li><li>Three</li><li>Four</li></ul>");
let ul = soup.find("ul")?.expect("a list");

let second = ul.children().nth(1).map(|li| li.text());
assert_eq!(second.as_deref(), Some("Two"));

let odd: Vec<String> = ul.children().step_by(2).map(|li| li.text()).collect();
assert_eq!(odd, ["One", "Three"]);
# Ok::<(), scrape_core::Error>(())
```

In Python use `ul.children[1]` and `ul.children[::2]`; in JavaScript use `ul.children[1]` and `ul.children.filter((_, i) => i % 2 === 0)`.

## What is rejected

These selectors are valid CSS in modern browsers but are **not accepted**. Using one is an error (`InvalidSelector`), never a silent non-match:

| Rejected | Why |
|----------|-----|
| `:has(...)`, `:is(...)`, `:where(...)` | These `selectors` extensions are not enabled |
| `:nth-child(2 of .x)` | The `of S` syntax is not enabled |
| `::before`, `::after`, any pseudo-element | A parsed document has no rendered boxes |
| `:hover`, `:focus`, `:active`, `:checked`, `:disabled`, any other state pseudo-class | No user interaction or form state exists |
| `:contains(...)`, `:eq(...)`, jQuery or Cheerio extensions | They are not CSS |
| Empty selector, unbalanced brackets, unknown syntax | Invalid CSS |

```rust
use scrape_core::{QueryError, Soup};

let soup = Soup::parse("<ul><li>x</li></ul>");

for bad in ["li:has(a)", "li::before", "li:hover", "li:contains(x)", "ul >", ""] {
    assert!(matches!(soup.find(bad), Err(QueryError::InvalidSelector { .. })), "{bad}");
}
```

To express `:has()`-style logic, find the candidates and test each one in code, for example by calling `find` on each candidate.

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
