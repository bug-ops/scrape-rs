# Selector Support Table

A one-page lookup of every selector feature. The explanations and runnable examples are in [CSS Selector Support](../intermediate/selectors.md).

Legend: **Yes** works as in CSS. **Rejected** raises an invalid-selector error.

## Simple selectors

| Selector | Example | Status |
|----------|---------|--------|
| Type | `div` | Yes (case-insensitive) |
| Universal | `*` | Yes |
| Class | `.item` | Yes (case-sensitive) |
| ID | `#main` | Yes (case-sensitive) |
| Attribute exists | `[href]` | Yes (name case-insensitive) |
| Attribute equals | `[type="text"]` | Yes |
| Attribute word | `[class~="a"]` | Yes |
| Attribute dash-prefix | `[lang\|="en"]` | Yes |
| Attribute prefix | `[href^="https"]` | Yes |
| Attribute suffix | `[src$=".png"]` | Yes |
| Attribute substring | `[href*="docs"]` | Yes |
| Case-insensitive value | `[data-id="abc" i]` | Yes |
| Unquoted non-identifier value | `[data-id=7]` | Rejected (quote it) |

## Combinators and lists

| Selector | Example | Status |
|----------|---------|--------|
| Descendant | `div p` | Yes |
| Child | `ul > li` | Yes |
| Adjacent sibling | `h1 + p` | Yes |
| General sibling | `h1 ~ p` | Yes |
| Selector list | `h1, h2` | Yes (results in document order) |
| Compound | `a.btn[href]:not(.off)` | Yes |

## Pseudo-classes

| Selector | Status |
|----------|--------|
| `:first-child`, `:last-child`, `:only-child` | Yes |
| `:empty`, `:root` | Yes |
| `:scope` | Yes (the element a query on a `Tag` starts from, else the root) |
| `:link`, `:any-link` | Yes (`a`, `area`, and `link` elements with `href`) |
| `:not(...)` | Yes, including complex selectors as arguments |
| `:nth-child(n)`, `:nth-last-child(n)` | Yes |
| `:first-of-type`, `:last-of-type`, `:only-of-type`, `:nth-of-type(n)`, `:nth-last-of-type(n)` | Yes |
| `:nth-child(n of S)`, `:nth-last-child(n of S)` | Yes |
| `:has(...)` | Yes (strict list; `:has()` cannot be nested) |
| `:is(...)`, `:where(...)` | Yes (strict lists) |
| `:checked`, `:disabled`, `:enabled`, `:required`, `:optional`, `:read-only` | Yes, from the markup, HTML elements only |
| `:selected` | Yes (extension: `option[selected]`) |
| `:lang(...)` | Yes (HTML elements only) |
| `:-scrape-contains("text")` | Yes (extension: case-sensitive substring of the text) |
| `:hover`, `:focus`, `:active`, `:visited` | Rejected |
| `:contains()`, `:eq()`, `:first`, `:last` (jQuery) | Rejected |

## Pseudo-elements

`::before`, `::after`, `::first-line`, `::slotted`, `::part`, and all others: **Rejected**.

## Streaming parser selectors

`StreamingSoup` handlers use a different, smaller matcher: it rejects every combinator, pseudo-classes such as `:empty` and `:last-child`, and `:has()`, `:is()`, form states, and `:-scrape-contains()`. It matches tags as written and compares decoded attribute values. See [Streaming Parser](../advanced/streaming.md#selectors-in-streaming-mode).

## `explain` specificity

`explain` and `scrape --explain` report specificity as `(ids, classes, elements)` by the CSS rules: `:not(...)` counts as its argument, and a selector list has the specificity of its most specific selector. Each count is clamped at 1023.
