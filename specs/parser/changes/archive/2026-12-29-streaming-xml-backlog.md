---
tags: [sdd, delta, parser]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# parser: streaming-xml-backlog

## ADDED

### FR-PARSE-038: XML parsing
WHERE feature `xml` is enabled, WHEN `Soup::parse_xml(xml, config)` is called THE SYSTEM SHALL build the same arena DOM with every element in `Namespace::Xml`, keeping names, prefixes, `xmlns` declarations and case as written. A leading U+FEFF is skipped; the XML declaration, doctype and processing instructions are dropped; text, CDATA and references form one text node; CR LF and CR become LF; whitespace-only text is dropped unless `preserve_whitespace`; comments follow `include_comments`, those outside the root going inside it. Predefined and numeric references are decoded in text and attribute values; DTD entities are never expanded and an unknown entity stays as written. Blank input yields an empty document. Nesting deeper than `max_depth` SHALL return `MaxDepthExceeded` in both modes before deeper nodes are built.
**Priority**: must
**Source**: `crates/scrape-core/src/parser/xml.rs`, `crates/scrape-core/src/soup.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_xml.rs`, `fuzz/fuzz_targets/parse.rs`

### FR-PARSE-039: XML recovery and strict mode
WHEN XML is malformed and `strict_mode` is set THE SYSTEM SHALL return `ParseError::MalformedXml { message, line }` with a 1-based line. Strict mode also rejects unquoted and valueless attributes, invalid names, `<` in values, disallowed characters, `--` in comments, a processing instruction without a valid target, a DOCTYPE inside or after the root, and a document without a root. Otherwise THE SYSTEM SHALL recover: a `&` that starts no reference, a reference to a character XML forbids, and a `<` that starts no markup stay as text (only `[CDATA[` as written starts CDATA); an end tag of an open ancestor closes every element down to it; an end tag without an open element is ignored; an unquoted or valueless attribute keeps the value as written or empty; of a repeated attribute the first wins, in linear time; elements open at the end are closed; an unfinished tag, comment or CDATA section ends the input; text or elements after the root are ignored.
**Priority**: must
**Source**: `crates/scrape-core/src/parser/xml.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_xml.rs`

### FR-PARSE-040: selectedcontent
WHEN an HTML document holds `selectedcontent` THE SYSTEM SHALL, after the parse, replace the content of the first `selectedcontent` of each single-choice `select` with a copy of its selected option: the last one marked `selected`, else in a drop-down the first enabled one; with none selected it is emptied. `script`, `frame`, `iframe`, `embed` and `object` elements (and SVG `script`) are not copied. A `select multiple` and later `selectedcontent` elements are left as written, and a copy that would pass `max_depth` is not made. The total work SHALL be linear in the input.
**Priority**: must
**Source**: `crates/scrape-core/src/parser/sink.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_dom.rs`

## MODIFIED

### FR-PARSE-023: Text independent of comment setting

**Old**: THE SYSTEM SHALL produce the same extracted text whether `include_comments` is `true` or `false`: a skipped comment ends the current text run so that blank text after it is not merged into text before it.

**New**: THE SYSTEM SHALL produce the same extracted text whether `include_comments` is `true` or `false`, also where html5ever moves text (after `</body>`, foster parenting): a skipped comment ends the current text run, so blank text after it is not merged into the text before it, and whitespace that a later run needs is kept.

### FR-PARSE-031: Parse error type

**Old**: THE SYSTEM SHALL define `#[non_exhaustive] ParseError` with `MaxDepthExceeded { max_depth, line }`, `EmptyInput`, `MalformedHtml { message, line }` and `InternalError(String)`; the messages of the two located variants end in `at line N`.

**New**: THE SYSTEM SHALL define `#[non_exhaustive] ParseError` with `MaxDepthExceeded { max_depth, line }`, `EmptyInput`, `MalformedHtml { message, line }`, `MalformedXml { message, line }` (feature `xml`) and `InternalError(String)`; the messages of the located variants end in `at line N`.

### FR-PARSE-032: Error position accessors

**Old**: WHEN `ParseError::line()` is called THE SYSTEM SHALL return the 1-based line of `MaxDepthExceeded` and `MalformedHtml` (counted from the start of a fragment) and `None` otherwise.

**New**: WHEN `ParseError::line()` is called THE SYSTEM SHALL return the 1-based line of `MaxDepthExceeded`, `MalformedHtml` and `MalformedXml` (counted from the start of a fragment) and `None` otherwise.

### Out of Scope: input of the HTML parser

**Old**: - Non-UTF-8 decoding inside the parser (input is `&str`; decoding happens in `Soup::parse_bytes`, see [[../soup-api/spec]]).

**New**: - Non-UTF-8 decoding inside the parser (input is `&str`; decoding happens in `Soup::parse_bytes`, see [[../soup-api/spec]]).
- XML from bytes, XML fragments, XML batches and streaming XML.

## Deviations

- `selectedcontent` is filled by one pass after the parse, not by `maybe_clone_an_option_into_selectedcontent`: html5ever 0.40.1 calls it only on an explicit `</option>`.
- Unlike the HTML standard, `select multiple` is not filled and only the first `selectedcontent` of a `select` is.
- A `<` that starts no markup is text in the default XML mode; the plan had no row for it.
