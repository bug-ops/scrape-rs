---
tags: [sdd, delta, soup-api]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# soup-api: streaming-xml-backlog

## ADDED

### FR-SOUP-046: Fragment from bytes
WHERE feature `encoding` is enabled, WHEN `Soup::parse_fragment_bytes(bytes, options, context, config)` is called THE SYSTEM SHALL return the document `parse_fragment_with_config` builds from the decoded text, with the `EncodingReport`, choosing the encoding as `parse_bytes` does.
**Priority**: must
**Source**: `crates/scrape-core/src/soup.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_bytes.rs`

## MODIFIED

### FR-SOUP-024: Name and attributes

**Old**: WHEN `name()`, `get(attr)`, `has_attr(attr)`, `attrs()` are called, THE SYSTEM SHALL return the stored tag name, the attribute value (exact, case-sensitive key), existence, and the full attribute map (`None` for non-elements).

**New**: WHEN `name()`, `get(attr)`, `has_attr(attr)`, `attrs()` are called, THE SYSTEM SHALL return the stored tag name, the attribute value, existence, and the full attribute map (`None` for non-elements). The name passed to `get` and `has_attr` is matched ignoring ASCII case on HTML elements and exactly on SVG, MathML and XML elements.

### FR-SOUP-027: HTML serialization

**Old**: WHEN `inner_html()` / `outer_html()` is called, THE SYSTEM SHALL serialize children / the element via `serialize_inner_html` / `serialize_node`.

**New**: WHEN `inner_html()` / `outer_html()` is called, THE SYSTEM SHALL serialize children / the element via `serialize_inner_html` / `serialize_node`. A document from `parse_xml` is written as XML without a declaration, with explicit end tags, with tab, LF and CR in attribute values and CR in text written as character references; it need not equal the input byte for byte and MUST NOT be inserted into an HTML page.
