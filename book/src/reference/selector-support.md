# Selector Support Table

A one-page lookup of every selector feature. The explanations and runnable examples are in [CSS Selector Support](../intermediate/selectors.md).

Legend: **Yes** works as in CSS. **Rejected** raises an invalid-selector error. **Unreliable** is accepted but can return wrong results or panic (see the notes under the table).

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
| `:link`, `:any-link` | Yes (`a`, `area`, and `link` elements with `href`) |
| `:not(...)` | Yes, including complex selectors as arguments |
| `:nth-child(n)`, `:nth-last-child(n)` | Unreliable except for the first or last position |
| `:first-of-type`, `:last-of-type`, `:only-of-type`, `:nth-of-type(n)`, `:nth-last-of-type(n)` | Unreliable |
| `:nth-child(n of S)` | Rejected |
| `:has()`, `:is()`, `:where()` | Rejected |
| `:hover`, `:focus`, `:active`, `:checked`, `:disabled`, `:visited`, and other state classes | Rejected |
| `:contains()`, `:eq()`, `:first`, `:last` (jQuery) | Rejected |

## Pseudo-elements

`::before`, `::after`, `::first-line`, `::slotted`, `::part`, and all others: **Rejected**.

## Notes on unreliable selectors

The counting pseudo-classes keep a per-query cache of sibling positions. When several sibling elements are tested in one query, the cache is consulted with a wrong key. The observable effects, in release builds, are missing or extra matches, for example `li:nth-child(2)` returning nothing and `li:nth-child(odd)` returning every item. Debug builds stop with a panic message `invalid cache`. A query that tests only one candidate (for example `:first-child` or `:nth-child(1)` on a single match) is not affected. Work around it by indexing `children`, as shown in [CSS Selector Support](../intermediate/selectors.md#picking-by-position).

## Streaming parser selectors

`StreamingSoup` handlers use a different, smaller matcher: it rejects `+` and `~`, and pseudo-classes such as `:empty` and `:last-child`. See [Streaming Parser](../advanced/streaming.md#selectors-in-streaming-mode).

## `explain` specificity

`explain` and `scrape --explain` report specificity as `(ids, classes, elements)`. Structural pseudo-classes add nothing, and `:not(...)` adds one class regardless of its argument, so the number is a rough guide, not a CSS-accurate value.
