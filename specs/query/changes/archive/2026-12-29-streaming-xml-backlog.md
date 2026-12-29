---
tags: [sdd, delta, query]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# query: streaming-xml-backlog

## ADDED

### FR-QRY-045: Selectors on XML documents
WHEN a selector runs on a document from `parse_xml` THE SYSTEM SHALL compare type names ignoring ASCII case (a prefix is written `media\:title`), match `:root` on the document element, and never match the link and form-state pseudo-classes or `:lang()`.
**Priority**: must
**Source**: `crates/scrape-core/src/query/{pseudo,find}.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_xml.rs`

## MODIFIED

### FR-QRY-002: Report invalid selectors as a typed error

**Old**: WHEN the selector string cannot be parsed, THE SYSTEM SHALL return `QueryError::InvalidSelector` with a span: line and column are 1-based, columns in UTF-16 units; `offset` is the byte offset in the selector. The position is where parsing stopped: the end of the list item that failed (its comma, or the end of the selector), not the offending token, because `cssparser` reports nothing better. The span covers that comma and is empty at the end of the input. `Display` is `invalid selector at line L, column C: <reason>`; the reason is this crate's own wording for the parser error kind, meant for people and not stable.

**New**: WHEN the selector string cannot be parsed, THE SYSTEM SHALL return `QueryError::InvalidSelector` with a span: line and column are 1-based, columns in UTF-16 units, offsets in bytes from 0. The span SHALL cover the offending token and be empty at the end of the input; an error inside `[...]` or a functional pseudo-class covers that whole construct, except that an unsupported name inside it is covered alone. `Display` is `invalid selector at line L, column C: <reason>`; the reason is this crate's own wording, meant for people and not stable.

### FR-QRY-005: `:link` and `:any-link`

**Old**: WHEN a selector contains `:link` or `:any-link`, THE SYSTEM SHALL match only `a`, `area` or `link` elements that carry an `href` attribute.

**New**: WHEN a selector contains `:link` or `:any-link`, THE SYSTEM SHALL match only `a`, `area` or `link` elements of HTML, SVG or MathML that carry an `href` attribute; XML elements never match.

### FR-QRY-023: Extract attributes by selector

**Old**: WHEN `select_attr(doc, selector, attr)` or `select_attr_within` is called, THE SYSTEM SHALL return one `Option<String>` per match, `Some(value)` if the element has the attribute (exact, case-sensitive key lookup) and `None` otherwise.

**New**: WHEN `select_attr(doc, selector, attr)` or `select_attr_within` is called, THE SYSTEM SHALL return one `Option<String>` per match, `Some(value)` if the element has the attribute and `None` otherwise. The name is looked up ignoring ASCII case on HTML elements and exactly on SVG, MathML and XML elements.

### FR-QRY-026: `Filter::matches` semantics

**Old**: WHEN `Filter::matches(doc, id)` is called, THE SYSTEM SHALL return `true` only for element nodes where: the tag equals (ASCII case-insensitive) the tag criterion; the `id` attribute equals the id criterion exactly; every required class is an ASCII-whitespace-delimited token (case-sensitive); every attribute criterion exists and, if a value is given, equals it exactly (case-sensitive name and value).

**New**: WHEN `Filter::matches(doc, id)` is called, THE SYSTEM SHALL return `true` only for element nodes where: the tag equals (ASCII case-insensitive) the tag criterion; the `id` attribute equals the id criterion exactly; every required class is an ASCII-whitespace-delimited token (case-sensitive); every attribute criterion exists and, if a value is given, equals it exactly. Criterion names are looked up as `Tag::get` looks them up (FR-SOUP-024).

### FR-QRY-042: Language pseudo-class

**Old**: WHEN `:lang(list)` is matched THE SYSTEM SHALL compare, by RFC 4647 extended filtering, the language of the nearest `lang` or `xml:lang` (HTML elements read `lang` first, SVG and MathML elements `xml:lang` first) for HTML elements, ignoring a `content-language` `meta`.

**New**: WHEN `:lang(list)` is matched THE SYSTEM SHALL compare, by RFC 4647 extended filtering, the language of the nearest `lang` or `xml:lang` (HTML elements read `lang` first, SVG and MathML elements `xml:lang` first) for HTML elements, ignoring a `content-language` `meta`. Elements of an XML document never match.

### FR-QRY-043: Text-containment pseudo-class

**Old**: WHEN `:-scrape-contains("text")` is matched THE SYSTEM SHALL require exactly one quoted, non-empty string and match elements whose subtree text contains it case-sensitively.

**New**: WHEN `:-scrape-contains("text")` is matched THE SYSTEM SHALL require exactly one quoted, non-empty string and match elements whose subtree text contains it case-sensitively. An empty string SHALL be refused with a reason saying that the argument must not be empty, and the span SHALL cover the argument.
