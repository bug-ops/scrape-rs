---
tags: [sdd, delta, query]
created: 2026-12-30
status: merged
related: ["[[../../spec]]"]
---

# query: gated-release-cli-records

## MODIFIED

### FR-QRY-040: Relational and list pseudo-classes

**Old**: WHEN `:has()`, `:is()`, `:where()` or `:nth-child(.. of S)` is matched THE SYSTEM SHALL follow CSS semantics and specificity, and the indexed fast path SHALL NOT take an id or class from a nested list. The cost of `:has()` and `of S` is documented in the `CompiledSelector` rustdoc.

**New**: WHEN `:has()`, `:is()`, `:where()` or `:nth-child(.. of S)` is matched THE SYSTEM SHALL follow CSS semantics and specificity, and the indexed fast path SHALL NOT take an id or class from a nested list. Within one query, matching `:has()` and `of S` SHALL take time in proportion to the number of elements (FR-QRY-046); the costs that remain (a new evaluation for every per-element call, `:-scrape-contains()`) are documented in the `CompiledSelector` rustdoc and the book.

### FR-QRY-046: Matching time of combinators and counting pseudo-classes

**Old**: WHEN a selector with combinators, also inside `:is()`, `:where()` or `:not()`, is matched against many elements THE SYSTEM SHALL evaluate each compound selector at most once per element, keeping at most 64 bytes per node for these answers. For counting pseudo-classes (`:nth-*`, `*-of-type`), also left of a combinator, THE SYSTEM SHALL walk each group of siblings once for each way of counting, shared by all selectors of the list (each written `of S` being a way of its own), so that the time stays linear in the number of elements. Exempt are what is inside `:has()`, combinators inside `:nth-child(.. of S)`, and lists with combinators in the same compound selector as one of these two.

**New**: WHEN a selector with combinators, also inside `:is()`, `:where()`, `:not()`, `:has()` or `:nth-child(.. of S)`, is matched against many elements within one query THE SYSTEM SHALL evaluate each compound selector at most once per element, keeping at most 64 bytes per node for these answers. For counting pseudo-classes (`:nth-*`, `*-of-type`, `of S`) it SHALL walk each group of siblings once for each way of counting, shared by all selectors of the list, so that the time stays linear in the number of elements. `:has()` SHALL be evaluated without recursion on tree depth or sibling count. Answers are not kept between calls: `Tag::find*`, `select*`, `matches` or `closest` called once per element start over each time, and `:-scrape-contains()` costs the number of nodes times the depth.
