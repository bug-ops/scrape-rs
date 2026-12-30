---
tags:
  - sdd
  - spec
  - parser
created: 2026-12-20
status: reverse-engineered
related:
  - "[[plan]]"
  - "[[tasks]]"
  - "[[../dom/spec]]"
  - "[[../product/SRS]]"
---

# Parser Specification

Reverse-engineered from `crates/scrape-core/src/parser/*` and the parse-error parts of `crates/scrape-core/src/error.rs` at version 0.3.0 (changes up to #336). The parser turns UTF-8 HTML into a [[../dom/spec|DOM]] using `html5ever` through a custom `TreeSink`.

## 1. Overview

### Problem

Real-world HTML is malformed. Consumers need a browser-grade tree (HTML5 error recovery) built directly into the arena DOM, with bounded resource use, predictable whitespace/comment handling, and a way to reject bad input.

### Goal

Parse full documents and fragments with `html5ever`, build `DocumentImpl<Building>` directly through `DocBuilderSink`, enforce `max_depth`, `max_attributes` and `max_extra_nodes` always, optionally fail on the first HTML5 parse error (`strict_mode`), and report failures as typed `ParseError` values wrapped by `Error::Parse`.

### Out of Scope

- Streaming/`lol_html` parsing (see [[../streaming/spec]]).
- CSS querying and serialization (see [[../query/spec]], [[../soup-api/spec]]).
- Non-UTF-8 decoding inside the parser (input is `&str`; decoding happens in `Soup::parse_bytes`, see [[../soup-api/spec]]).
- XML from bytes, XML fragments, XML batches and streaming XML.
- Retrieval of HTML from files/URLs (see [[../soup-api/spec]], [[../cli/spec]]).
- Parse warnings (removed, #333).

## 2. User Stories

### US-PARSE-001: Parse a malformed page

**AS A** scraper author **I WANT** unclosed and misnested tags recovered like a browser **SO THAT** queries behave as on a rendered page.
- **GIVEN** `<div><span>` **WHEN** parsed with the default config **THEN** a tree with html/body wrappers is returned without error.

### US-PARSE-002: Reject malformed input

**AS A** data-quality pipeline author **I WANT** `strict_mode` **SO THAT** non-conforming HTML is refused.
- **GIVEN** `<!DOCTYPE html><html><body></span></body></html>` **WHEN** parsed with `strict_mode(true)` **THEN** `ParseError::MalformedHtml` is returned.

### US-PARSE-003: Bound hostile nesting

**AS A** service operator **I WANT** a nesting limit **SO THAT** crafted documents cannot overflow stacks or memory.
- **GIVEN** `max_depth = 3` and five nested `div`s **WHEN** parsed **THEN** `ParseError::MaxDepthExceeded { max_depth: 3 }` is returned in strict and non-strict mode.

### US-PARSE-004: Parse a snippet in context

**AS A** library user **I WANT** to parse `<tr><td>A</td></tr>` as a child of `tbody` **SO THAT** I get table rows without wrappers.
- **GIVEN** context `tbody` **WHEN** `parse_fragment_with_context` runs **THEN** a document rooted at the single element (or a container for several) is returned.

### US-PARSE-005: Faithful text

**AS A** text extractor **I WANT** whitespace inside text runs preserved **SO THAT** `a &amp; b` stays `a & b`.
- **GIVEN** `<p>a &amp; b</p>` **WHEN** parsed with default config **THEN** the text is `a & b`.

### US-PARSE-006: Comments on demand

**AS A** user **I WANT** to opt into comment nodes **SO THAT** I can read or round-trip them without changing text extraction.
- **GIVEN** `include_comments = true` **WHEN** a comment precedes `<html>` **THEN** it becomes the first child of the root element, not the root.

## 3. Functional Requirements

### FR-PARSE-001: Sealed parser trait
THE SYSTEM SHALL expose a sealed `Parser` trait (`parse`, `parse_with_config`) implemented only by the unit struct `Html5everParser`; `parse_with_config` takes `&SoupConfig`.
**Priority**: must
**Source**: `crates/scrape-core/src/parser/`
**Verified by**: `parser/tests.rs` `test_default_parser`, `test_parse_simple_html`

### FR-PARSE-002: Default parse
WHEN `Parser::parse(html)` is called THE SYSTEM SHALL parse with `SoupConfig::default()`; WHEN `html` is empty or ASCII-whitespace-only it SHALL return `Err(ParseError::EmptyInput)`.
**Priority**: must
**Source**: `parser/mod.rs` (`Parser::parse`), `parser/html5.rs`
**Verified by**: `parser/tests.rs` `test_parse_empty_input`, `test_parse_whitespace_only`

### FR-PARSE-003: Configured parse
WHEN `parse_with_config(html, config)` is called THE SYSTEM SHALL honor `max_depth`, `preserve_whitespace`, `include_comments` and `strict_mode` and return `ParseResult<Document>` (`Result<Document, ParseError>`).
**Priority**: must
**Source**: `parser/html5.rs`, `parser/mod.rs`
**Verified by**: `parser/tests.rs` `test_parse_with_comments_included`, `test_parse_without_comments`, `test_parse_with_max_depth_exceeded`, `tests/acceptance_271.rs`

### FR-PARSE-004: Capacity hint
WHEN `Html5everParser::parse_with_config_and_capacity(html, config, capacity)` is called THE SYSTEM SHALL pre-allocate the arena for `capacity` nodes, with the same blank-input and error semantics as `parse_with_config` (default capacity 256).
**Priority**: should
**Source**: `parser/html5.rs`, `soup.rs` (`estimate_node_count`)
**Verified by**: none direct; exercised by every `Soup::parse_with_config` test

### FR-PARSE-005: Parse configuration
THE SYSTEM SHALL configure parsing with `SoupConfig` only (there is no `ParseConfig`), with defaults `max_depth = 512`, `max_attributes = 1024`, `max_extra_nodes = 100000` and `preserve_whitespace`, `include_comments`, `strict_mode` all `false`.
**Priority**: must
**Source**: `crates/scrape-core/src/config.rs`
**Verified by**: `parser/tests.rs` `test_parse_config_default` (does not assert `strict_mode`), `test_parse_config_custom`

### FR-PARSE-006: HTML whitespace is ASCII
THE SYSTEM SHALL treat only ASCII whitespace (`str::trim_ascii`: space, tab, LF, FF, CR) as blank for the empty-input check and whitespace-text filtering; U+00A0 and U+3000 are content.
**Priority**: must
**Source**: `parser/mod.rs` (`is_html_whitespace`)
**Verified by**: `tests/issue_batch_317.rs` `test_non_ascii_space_text_between_elements_is_kept`, `test_non_ascii_space_only_cell_is_kept_and_not_empty`, `test_foster_parented_non_ascii_space_is_kept`, `test_non_ascii_space_only_input_is_not_empty`

### FR-PARSE-007: Soup-level blank input yields an empty document
WHEN `Soup::parse_with_config` or `Soup::parse_fragment_with_config` receives blank input THE SYSTEM SHALL return `Ok` with an empty document, whereas the lower-level `Parser` and `parse_fragment_impl` return `EmptyInput`; `Soup::parse`, `parse_fragment`, `parse_fragment_with_context` SHALL map every error to an empty document.
**Priority**: must
**Source**: `crates/scrape-core/src/soup.rs` (`parse_with_config`, `parse_fragment_with_config`, `parse`, `parse_fragment_with_context`)
**Verified by**: `tests/acceptance_271.rs` `test_parse_with_config_blank_input_is_an_empty_document`, `tests/navigation.rs` `navigation_empty_document`

### FR-PARSE-008: Direct tree construction
THE SYSTEM SHALL feed the `html5ever` tokenizer and tree builder the input in short pieces, building into `DocBuilderSink`, a `TreeSink` that writes nodes into `DocumentImpl<Building>` and finishes with `build()` (index built at that point); no `Rc`/`RefCell` DOM is produced.
**Priority**: must
**Source**: `parser/feed.rs`, `parser/sink.rs` (`DocBuilderSink`, `parse_html_document`, `finish_document`)
**Verified by**: `parser/tests.rs` `test_parse_simple_html`, `test_parse_sibling_relationships`; `tests/parse_regressions.rs`

### FR-PARSE-009: Element names and attributes
WHEN an element is created THE SYSTEM SHALL store the html5ever local name (lowercase for HTML) and all attributes as `String` pairs; attributes with a namespace prefix SHALL be keyed `"{prefix}:{local}"` (`xlink:href`, `xml:lang`), in source order; the element namespace (HTML, SVG or `MathML`) is stored on the node.
**Priority**: must
**Source**: `parser/sink.rs` (`SinkInner::make_element`)
**Verified by**: `parser/tests.rs` `test_parse_tag_names_lowercase`, `test_parse_preserves_attributes`, `test_parse_records_element_namespaces`; `tests/accept_batch342_dom.rs` `test_get_namespaced_attribute_by_its_source_name`

### FR-PARSE-010: Attribute merging
WHEN html5ever asks to add attributes to an existing element (`add_attrs_if_missing`, for example a second `<html>` or `<body>` tag) THE SYSTEM SHALL add only attributes not already present.
**Priority**: should
**Source**: `parser/sink.rs` (`TreeSink::add_attrs_if_missing`)
**Verified by**: none found

### FR-PARSE-011: Text coalescing
WHEN html5ever delivers consecutive character chunks for the same position THE SYSTEM SHALL merge them into one text node.
**Priority**: must
**Source**: `parser/sink.rs` (`SinkInner::add_text`, `merge_text`)
**Verified by**: `parser/sink.rs` `test_text_coalescing_in_h1`; `tests/issue_322.rs` `test_whitespace_around_character_references_is_kept`

### FR-PARSE-012: Blank text dropped by default
WHEN `preserve_whitespace` is `false` THE SYSTEM SHALL omit text nodes consisting only of ASCII whitespace, including whitespace held back and then followed by a node (held run dropped when a node takes its place).
**Priority**: must
**Source**: `parser/sink.rs` (`add_text`, `end_text_run`, `end_text_run_at_child`)
**Verified by**: `parser/tests.rs` `test_parse_skips_whitespace_text`; `tests/issue_322.rs` `test_whitespace_only_text_is_still_dropped_by_default`, `test_held_whitespace_is_dropped_when_a_node_takes_its_place`

### FR-PARSE-013: Whitespace preserved on request
WHEN `preserve_whitespace` is `true` THE SYSTEM SHALL keep whitespace-only text nodes unchanged.
**Priority**: must
**Source**: `parser/sink.rs` (`add_text` condition on `config.preserve_whitespace`)
**Verified by**: `parser/tests.rs` `test_parse_preserves_whitespace_when_configured`; `tests/issue_322.rs` (parameterised over `preserve`)

### FR-PARSE-014: Whitespace inside a text run survives chunking
WHEN html5ever splits one logical text run into chunks at line breaks or character references (including foster-parented text and fragments) THE SYSTEM SHALL keep whitespace between and next to the chunks (for example `a &amp; b` is `a & b`, `Hello\r\nWorld` is kept) and shall keep the space preceding a table when foster-parented text is inserted before it.
**Priority**: must
**Source**: `parser/sink.rs` (`pending_blank`, `blank_before_table`, `TextSlot`, `end_text_run_at_child`)
**Verified by**: `tests/issue_322.rs` `test_whitespace_around_character_references_is_kept`, `test_crlf_between_words_is_kept`, `test_foster_parented_text_keeps_its_whitespace`, `test_fragment_text_keeps_its_whitespace`, `test_foster_parented_text_keeps_the_space_before_its_table`

### FR-PARSE-015: Maximum nesting depth
WHEN an element or text node would sit deeper than `config.max_depth` THE SYSTEM SHALL not attach that node, stop parsing (FR-PARSE-043) and return `Err(ParseError::MaxDepthExceeded { max_depth, line })` regardless of `strict_mode`, where `line` is the source line at which the depth was first exceeded.
**Priority**: must
**Source**: `parser/sink.rs` (`SinkInner::attach`, `set_depth`, `check`)
**Verified by**: `crates/scrape-core/tests/accept_362.rs`

### FR-PARSE-016: Depth recalculation on restructuring
WHEN nodes are moved (foster parenting through `append_before_sibling`, adoption agency, `reparent_children`, filling a detached element, template contents) THE SYSTEM SHALL recompute the depth of the moved subtree under its new parent and apply the limit to it; template contents inherit the template's depth.
**Priority**: must
**Source**: `parser/sink.rs` (`recalc_subtree_depths`, `insert_before`, `attach`, `TreeSink::reparent_children`)
**Verified by**: `tests/parse_regressions.rs` `test_max_depth_boundary_for_foster_parented_subtree`; `tests/acceptance_271.rs` `test_parse_with_config_foster_parented_depth_is_enforced`

### FR-PARSE-017: Depth limit cannot be bypassed
WHEN misnested formatting elements make the adoption agency re-parent large subtrees THE SYSTEM SHALL still fail with `MaxDepthExceeded` under the default `max_depth = 512`, so a crafted document cannot create a tree deep enough to overflow a recursive consumer.
**Priority**: must
**Source**: `parser/sink.rs` (`attach`: `recalc_subtree_depths` for detached filled elements)
**Verified by**: `tests/parse_regressions.rs` `test_adoption_agency_cannot_bypass_default_max_depth`

### FR-PARSE-018: Zero depth limit
WHEN `max_depth` is `0` THE SYSTEM SHALL fail any non-blank input with `MaxDepthExceeded { max_depth: 0 }`.
**Priority**: should
**Source**: `parser/sink.rs` (`attach`, root depth 1 greater than 0)
**Verified by**: `parser/tests.rs` `test_parse_with_max_depth_zero`

### FR-PARSE-019: Strict mode
WHEN `strict_mode` is `true` and html5ever reports at least one parse error THE SYSTEM SHALL return `Err(ParseError::MalformedHtml { message, line })` carrying the first reported message and its line.
**Priority**: must
**Source**: `parser/sink.rs` (`TreeSink::parse_error`, `SinkInner::check`); CHANGELOG [0.3.0] (#321); `book/src/intermediate/configuration.md` "`strict_mode`: reject malformed input"
**Verified by**: `crates/scrape-core/tests/accept_362.rs`

### FR-PARSE-020: Recovery in non-strict mode
WHEN `strict_mode` is `false` THE SYSTEM SHALL discard html5ever parse errors and recover per the HTML5 algorithm, never panicking on malformed input.
**Priority**: must
**Source**: `parser/sink.rs` (`check`)
**Verified by**: `parser/tests.rs` `test_parse_malformed_html_no_panic` (assertion is trivially true), `tests/phase19_edge_cases.rs` `test_unclosed_tags`, `test_mismatched_tags`, `test_nested_invalid_structure`, `test_self_closing_tags_with_content`

### FR-PARSE-021: Comment handling
WHEN `include_comments` is `false` THE SYSTEM SHALL create no comment nodes; WHEN `true` it SHALL create `NodeKind::Comment` nodes at their tree position.
**Priority**: must
**Source**: `parser/sink.rs` (`TreeSink::create_comment`, `SinkHandle::Phantom`)
**Verified by**: `parser/tests.rs` `test_parse_with_comments_included`, `test_parse_without_comments`

### FR-PARSE-022: Comments outside the root element
WHEN comments appear before the first element THE SYSTEM SHALL keep them aside and, once the root element is set, append them as its first children (a comment never becomes the root); WHEN comments appear after the root closes THE SYSTEM SHALL append them as children of the root element in order.
**Priority**: must
**Source**: `parser/sink.rs` (`leading_comments`, `adopt_document_child`, `attach` with `SinkHandle::Document`)
**Verified by**: `tests/parse_regressions.rs` `test_leading_comment_does_not_become_root`; `tests/issue_batch_317.rs` `test_comments_after_root_are_kept`

### FR-PARSE-023: Text independent of comment setting
THE SYSTEM SHALL produce the same extracted text whether `include_comments` is `true` or `false`, also where html5ever moves text (after `</body>`, foster parenting): a skipped comment ends the current text run, so blank text after it is not merged into the text before it, and whitespace that a later run needs is kept.
**Priority**: must
**Source**: `parser/sink.rs` (`skip_comment`)
**Verified by**: `tests/issue_322.rs` `test_text_does_not_depend_on_include_comments`, `crates/scrape-core/tests/accept_447_dom.rs`

### FR-PARSE-024: Unrepresented constructs
THE SYSTEM SHALL drop processing instructions and doctype declarations (not represented in the DOM) and ignore quirks mode.
**Priority**: should
**Source**: `parser/sink.rs` (`create_pi`, `append_doctype_to_document`, `set_quirks_mode`)
**Verified by**: none found

### FR-PARSE-025: Template contents
WHEN a `<template>` element is created THE SYSTEM SHALL create the element plus a detached `template-contents` node, route children into the detached node (including text), keep nested templates, and register the pair through `set_template_contents` so contents are serialized but absent from selectors and text.
**Priority**: must
**Source**: `parser/sink.rs` (`SinkHandle::Template`, `make_element`, `TreeSink::append`, `get_template_contents`)
**Verified by**: `tests/issue_327_331.rs` `test_template_contents_are_serialized`, `test_template_contents_stay_out_of_selectors_and_text`, `test_nested_template_contents_are_kept`, `test_template_in_head_and_table_keeps_contents`, `test_fragment_template_contents_are_serialized`

### FR-PARSE-026: Root selection
WHEN the first element is appended to the virtual document node THE SYSTEM SHALL make it the document root; later top-level nodes are appended under that root.
**Priority**: must
**Source**: `parser/sink.rs` (`attach`, `adopt_document_child`)
**Verified by**: `tests/parse_regressions.rs` `test_leading_comment_does_not_become_root`; `parser/tests.rs` `test_parse_simple_html`

### FR-PARSE-027: Fragment parsing
WHEN `parse_fragment_impl(html, context, config)` is called THE SYSTEM SHALL return `EmptyInput` for blank input and otherwise parse via `html5ever::parse_fragment` with a context element named `context` in the HTML namespace.
**Priority**: must
**Source**: `parser/fragment.rs` (`parse_fragment_impl`), `parser/sink.rs` (`parse_html_fragment`)
**Verified by**: `parser/fragment.rs` tests `test_parse_fragment_empty_returns_error`, `test_parse_fragment_whitespace_returns_error`, `test_parse_fragment_with_context_table`, `test_parse_fragment_with_context_body`

### FR-PARSE-028: Fragment root normalisation
WHEN a fragment has exactly one retained child THE SYSTEM SHALL make that child the document root, detached from its parent (no hidden wrapper ancestors); WHEN it has several THE SYSTEM SHALL use the fragment container (the `body` child of `html` if present, otherwise html5ever's synthetic root element) as root.
**Priority**: must
**Source**: `parser/sink.rs` (`finish_fragment`, `unwrap_single_element_child`)
**Verified by**: `tests/acceptance_269.rs` `test_parse_fragment_single_element_is_root_and_indexed`; `tests/issue_batch_317.rs` `test_fragment_root_has_no_parent`; multi-root container identity: none found (see Open Questions)

### FR-PARSE-029: Fragment content filtering and empty result
THE SYSTEM SHALL count as retained fragment children only elements, comments when `include_comments`, and text that is non-blank or `preserve_whitespace`; WHEN none remain it SHALL return `Document::default()` (no root).
**Priority**: must
**Source**: `parser/sink.rs` (`finish_fragment`)
**Verified by**: `tests/issue_322.rs` `test_fragment_of_excluded_comment_has_no_root`

### FR-PARSE-030: Fragment and document share the depth budget
THE SYSTEM SHALL charge a fragment the same depth as in a document by starting the root at depth 1 for context `html` and 2 for every other context, so the same nesting limit applies for contexts `body`, `html`, `div`, `section`, `head`.
**Priority**: must
**Source**: `parser/sink.rs` (`parse_html_fragment`: `root_depth`)
**Verified by**: `tests/issue_327_331.rs` `test_fragment_and_document_share_depth_limit`; `parser/fragment.rs` `test_parse_fragment_max_depth`; `tests/acceptance_271.rs` `test_parse_fragment_with_config_depth_exceeded_is_an_error`

### FR-PARSE-031: Parse error type
THE SYSTEM SHALL define `#[non_exhaustive] ParseError` with `MaxDepthExceeded { max_depth, line }`, `TooManyAttributes { max_attributes, line }`, `TooManyNodes { max_extra_nodes, line }`, `EmptyInput`, `MalformedHtml { message, line }`, `MalformedXml { message, line }` (feature `xml`) and `InternalError(String)`; the messages of the located variants end in `at line N`.
**Priority**: must
**Source**: `crates/scrape-core/src/parser/error.rs`
**Verified by**: `parser/error.rs` tests

### FR-PARSE-032: Error position accessors
WHEN `ParseError::line()` is called THE SYSTEM SHALL return the 1-based line of `MaxDepthExceeded`, `TooManyAttributes`, `TooManyNodes`, `MalformedHtml` and `MalformedXml` (counted from the start of a fragment) and `None` otherwise.
**Priority**: could
**Source**: `crates/scrape-core/src/parser/error.rs`
**Verified by**: `crates/scrape-core/tests/accept_362.rs`

### FR-PARSE-033: Error wrapping
WHEN a `ParseError` crosses the high-level API THE SYSTEM SHALL wrap it as `Error::Parse(ParseError)` (via `#[from]`, Display `failed to parse HTML`) keeping it as `source()`.
**Priority**: must
**Source**: `crates/scrape-core/src/error.rs` (`Error::Parse`)
**Verified by**: `tests/acceptance_273.rs` `test_error_from_parse_error_keeps_the_source`; `error.rs` test `test_error_display`

### FR-PARSE-034: Source location types
THE SYSTEM SHALL provide `SourcePosition { line, column, offset }`, `SourceSpan { start, end }` (`len`, `is_empty` with saturating subtraction) and `SpanContext::from_source` / `format_highlight` (line text, caret underline of at least one `^`; a multi-line span underlines to end of the first line).
**Priority**: could
**Source**: `crates/scrape-core/src/error.rs`
**Verified by**: `error.rs` tests `test_source_position_creation`, `test_source_span_length`, `test_source_span_empty`, `test_span_context_formatting`, `test_span_context_multiline_span`, `test_span_context_single_char`, `test_span_context_invalid_line`

### FR-PARSE-035: MathML integration points
WHEN html5ever flags an element as a MathML annotation-xml integration point THE SYSTEM SHALL remember it and answer `is_mathml_annotation_xml_integration_point` accordingly.
**Priority**: should
**Source**: `parser/sink.rs` (`make_element`, `is_mathml_annotation_xml_integration_point`)
**Verified by**: none found

### FR-PARSE-036: Linear-time text accumulation
WHEN a document contains very long runs of line breaks or text chunks THE SYSTEM SHALL parse it in time linear in input size (only the new chunk is scanned when merging).
**Priority**: should
**Source**: `parser/sink.rs` (`add_text` doc comment)
**Verified by**: `tests/issue_322.rs` `test_long_line_break_runs_parse_in_linear_time` (400 000-character runs, 20 s ceiling)

### FR-PARSE-037: UTF-8 input only
THE SYSTEM SHALL accept `&str` in the `Parser` trait and map any I/O error from html5ever's reader to `ParseError::InternalError`; bytes of other encodings enter through `Soup::parse_bytes` ([[../soup-api/spec]]).
**Priority**: should
**Source**: `parser/sink.rs` (`parse_html_document`, `parse_html_fragment`), `book/src/basics/parsing.md`
**Verified by**: none found (the error path is practically unreachable for in-memory slices)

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

### FR-PARSE-041: Attributes per tag
WHEN a start or end tag of an HTML document or fragment has more than `config.max_attributes` attributes THE SYSTEM SHALL fail with `TooManyAttributes { max_attributes, line }`, without reading the rest of the input. A tag of at most that many distinct attributes is accepted when it is no longer than twice the limit in bytes; in a longer tag repeated names count too. Text, comments, raw text, attribute values and CDATA sections of SVG or MathML content that look like tags SHALL NOT count, also after a NUL character; `<![CDATA[` in HTML content stays a bogus comment.
**Priority**: must
**Source**: `parser/feed.rs`, `parser/sink.rs` (`admit_attributes`)
**Verified by**: `parser/limit_tests.rs`

### FR-PARSE-042: Node budget
WHEN an HTML parse creates elements whose total cost (1, plus 1 per attribute and per 64 bytes of attribute data) exceeds `16 + input_len / 2 + config.max_extra_nodes` THE SYSTEM SHALL fail with `TooManyNodes { max_extra_nodes, line }` and stop.
**Priority**: must
**Source**: `parser/sink.rs` (`ElementBudget`)
**Verified by**: `parser/limit_tests.rs`

### FR-PARSE-043: Stop at a passed limit
WHEN a limit (depth, attributes, nodes) is passed THE SYSTEM SHALL stop parsing there and report the first limit passed. A passed limit SHALL take precedence over strict-mode errors.
**Priority**: must
**Source**: `parser/feed.rs`, `parser/sink.rs` (`check`)
**Verified by**: `parser/limit_tests.rs`; `tests/acceptance_271.rs`

### FR-PARSE-044: Parse time and distinct names
Parse time SHALL NOT grow faster than the input with the number of distinct tag names.
**Priority**: must
**Source**: `parser/sink.rs` (`ElementNames`)
**Verified by**: `parser/limit_tests.rs`

### FR-PARSE-045: Byte order mark
WHEN the input starts with U+FEFF THE SYSTEM SHALL drop that one character; every other U+FEFF SHALL be kept as text.
**Priority**: must
**Source**: `parser/feed.rs`
**Verified by**: `parser/limit_tests.rs` `test_only_a_leading_byte_order_mark_is_dropped`

## 4. Non-Functional Requirements

### NFR-SEC-PARSE-001: Resource bound on nesting
Nesting SHALL be capped by `max_depth` (default 512) for documents and fragments; moves cannot bypass it. See FR-PARSE-015..017.

### NFR-PERF-PARSE-001: Linear parse time
Whitespace and text merging SHALL be linear (FR-PARSE-036). Memory for error reporting is O(1): only the first passed limit (`passed_limit`) and, in strict mode, the first html5ever error (`strict_error`) are kept.

### NFR-PERF-PARSE-002: Pre-sized arena
Parsing SHALL accept a capacity hint to avoid arena growth (FR-PARSE-004).

### NFR-REL-PARSE-001: Never panic on input
Arbitrary input SHALL NOT panic the parser (exception: `get_template_contents` panics if html5ever calls it for a non-template handle, which html5ever does not do; see Open Questions).

### NFR-COM-PARSE-001: HTML5 conformance
Tree construction SHALL follow the html5ever HTML5 algorithm, including adoption agency, foster parenting, templates and MathML integration points.

### NFR-MNT-PARSE-001: Sealed parser trait
Adding parsers SHALL not break users: `Parser` is sealed.

### NFR-USE-PARSE-001: Typed, source-chained errors
Failures SHALL be typed (`ParseError`) and wrapped by `Error::Parse` retaining the cause (#273).

### NFR-POR-PARSE-001: Same behaviour on all targets
The parser has no platform-specific code and is used unchanged by the Python, Node.js and WASM bindings, where constructors and batch parsing raise on parse errors (CHANGELOG #321).

## 5. Data Model

| Type | Fields | Notes |
|---|---|---|
| `SoupConfig` | `max_depth: usize`, `max_attributes: usize`, `max_extra_nodes: usize`, `preserve_whitespace: bool`, `include_comments: bool`, `strict_mode: bool` | `#[non_exhaustive]`, see [[../soup-api/spec]] |
| `ParseError` | see FR-PARSE-031 | `#[non_exhaustive]`, `thiserror` |
| `ParseResult<T>` | `Result<T, ParseError>` | |
| `Html5everParser` | unit struct | `Debug, Default, Clone, Copy` |
| `SinkHandle` | `Document`, `Node(NodeId)`, `Template(NodeId, NodeId)`, `Phantom` | crate-internal |
| `SinkInner` | document, config, `depth_map`, `root_depth`, `pending_blank`, `blank_before_table`, `leading_comments`, `passed_limit`, `strict_error`, `budget`, `mathml_annotation_integration_points` | crate-internal |
| `TextSlot` | `LastChildOf(NodeId)` / `Before(NodeId)` | where a text run lands |
| `Error` (parse part) | `Error::Parse(ParseError)` | in `error.rs` |
| `SourcePosition`, `SourceSpan`, `SpanContext` | see FR-PARSE-034 | `error.rs` |

## 6. Edge Cases and Error Handling

| Case | Behaviour | Source |
|---|---|---|
| Empty or ASCII-blank input | `Parser`: `EmptyInput`; `Soup`: empty document | `html5.rs`, `soup.rs` |
| Only NBSP / U+3000 | parsed, text kept | `is_html_whitespace` |
| `max_depth` exceeded | `MaxDepthExceeded`, in both modes; offending nodes not attached | `sink.rs` |
| `max_depth = 0` | any content fails | `parser/tests.rs` |
| Strict + html5ever parse error | `MalformedHtml` with first message and its line | `sink.rs` `check` |
| Strict + depth exceeded | `MaxDepthExceeded` wins | `check` order |
| Tag over `max_attributes`, or node budget spent | `TooManyAttributes` / `TooManyNodes`; `Soup::parse` and `parse_fragment` return an empty document | `feed.rs`, `sink.rs` |
| Missing doctype in strict mode | rejected for full documents (per CHANGELOG/docs), not tested | docs |
| Comment before `<html>` | first child of root, not root | `adopt_document_child` |
| Comment after `</html>` | appended under root | `attach` |
| Fragment of only an excluded comment | no root | `finish_fragment` |
| Fragment, single element | element is root, no parent | `finish_fragment` |
| Unknown fragment context name | passed to html5ever as a plain HTML element name | `parse_html_fragment` |
| Processing instruction | dropped | `create_pi` |
| Whitespace between chunks / foster parenting | preserved | FR-PARSE-014 |

## 7. Success Criteria

- SC-PARSE-001: `cargo nextest run -p scrape-core` passes `parser/*` unit tests and `tests/parse_regressions.rs`, `tests/issue_322.rs`, `tests/issue_327_331.rs`, `tests/issue_batch_317.rs`, `tests/acceptance_269/271/273.rs`.
- SC-PARSE-002: Default-config parse of a crafted adoption-agency document fails with `MaxDepthExceeded` rather than overflowing the stack.
- SC-PARSE-003: Text extracted from a document is identical with and without `include_comments`.
- SC-PARSE-004: A 400 000-line-break document parses in under 20 s.
- SC-PARSE-005: `ParseError` converts to `Error::Parse` with `source()` preserved.

## 8. Agent Boundaries

**Always**
- Route every new tree-restructuring callback through depth recalculation (`recalc_subtree_depths`).
- Keep whitespace handling covered by `tests/issue_322.rs`-style tests for both `preserve_whitespace` values and both `include_comments` values.
- Keep `Parser` sealed and `SoupConfig`/`ParseError` `#[non_exhaustive]`.

**Ask first**
- Changing the definition of blank (ASCII vs Unicode) or the empty-input contract.
- Changing what `ParseError::line()` points at.
- Changing which html5ever errors strict mode treats as fatal.

**Never**
- Reintroduce `markup5ever_rcdom` or an `Rc`/`RefCell` DOM.
- Skip the depth check on any attach/move path.
- Panic on user-controlled input.

## 9. Open Questions

> [!question] Strict mode and missing doctype: documented, untested
> `book/src/intermediate/configuration.md` and CHANGELOG state a document without `<!DOCTYPE html>` is rejected in strict mode. This relies on html5ever emitting a parse error for the initial insertion mode; no test asserts it, and fragments are not subject to it.

> [!question] Multi-root fragment container is unverified and the in-file test is stale
> `parser/fragment.rs` `test_parse_fragment_multiple_roots` comments that "the body element is the container" but asserts only that the root name is non-empty. By code reading, `finish_fragment` falls back to html5ever's synthetic root element (named `html`) because body-context fragments are not wrapped in `body`; no test pins the container tag, so `Soup::parse_fragment("<span>A</span><span>B</span>")` has an unspecified root name.

> [!question] `Soup::parse` hides all errors
> `Soup::parse` and `parse_fragment*` swallow `ParseError` (including `MaxDepthExceeded`) and return an empty document (`soup.rs:172-174`, `279-282`), so a hostile deep document silently yields an empty result. Documented in `book/src/basics/parsing.md` and `book/src/intermediate/errors.md`, but a footgun.

> [!question] Contract difference `Parser` vs `Soup` for blank input
> `Html5everParser::parse("")` is `Err(EmptyInput)` while `Soup::parse_with_config("")` is `Ok(empty)`. Both documented, but the strict-mode combination test only covers the `Soup` side.

> [!question] `get_template_contents` panics
> `TreeSink::get_template_contents` calls `panic!` for non-template handles (`parser/sink.rs:513`), against the no-panic constitution; safe only as long as html5ever honors its contract.

> [!question] Trivial assertions in tests
> `parser/tests.rs` `test_parse_malformed_html_no_panic` asserts `is_ok() || is_err()` (always true) and `test_parse_unicode_content` contains no Unicode (`"Hello"`). `test_parse_config_default` omits `strict_mode`.

> [!question] Module docs examples are not compiled
> `parser/mod.rs` module and `Parser` trait docs use `rust,ignore` blocks, so drift in them is not caught by `cargo test --doc` (the `Html5everParser` struct doc example is compiled).

## 10. See Also

- [[plan]]
- [[tasks]]
- [[../dom/spec]]
- [[../soup-api/spec]] (high-level wrappers and `SoupConfig`)
- [[../streaming/spec]]
- [[../product/SRS]]
