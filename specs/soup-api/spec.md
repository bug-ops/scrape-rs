---
tags: [sdd, spec, soup-api]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[../product/SRS]]", "[[../query/spec]]"]
---

# Soup API Specification

> [!note]
> Reverse-engineered from `crates/scrape-core/src/{soup,tag,serialize,error,utils,lib}.rs` (version 0.3.0, `[0.3.0]` changelog applied). Parser internals, DOM arena and streaming belong to other capabilities; they appear here only as dependencies.

## 1. Overview

### Problem

Users of `scrape-core` need one ergonomic entry point to parse HTML and navigate, query and serialize the result, with a stable error model and a single public export surface that the Python, Node.js and WASM bindings and the CLI all wrap.

### Goal

- `Soup` and `SoupConfig`: parse documents and fragments, query, extract, serialize (`soup.rs`).
- `Tag<'a>`: a `Copy` borrowed element handle with attribute access, text, serialization, navigation and scoped queries (`tag.rs`).
- `serialize`: `serialize_node`, `serialize_inner_html`, `collect_text`, `HtmlSerializer` (`serialize.rs`).
- `Error`, `Result`, `SourcePosition`, `SourceSpan`, `SpanContext` (`error.rs`).
- `utils`: `escape_text`, `escape_attr`, `is_void_element` (`utils.rs`).
- The crate root export surface (`lib.rs`).

### Out of Scope

- Selector semantics ([[../query/spec]]).
- Parser/tree-builder behavior, DOM arena and typestate, `parallel`, `streaming` modules.
- Document mutation (the DOM is sealed after parsing).
- Binding-specific wrappers (`scrape-py`, `scrape-node`, `scrape-wasm`) and the CLI.

## 2. User Stories

### US-SOUP-001: Parse HTML leniently
**AS A** scraper author **I WANT** `Soup::parse(html)` to never fail **SO THAT** I can query arbitrary web pages.
- GIVEN malformed HTML `<div><span>unclosed` WHEN parsed THEN `find("span")` returns the span with text `unclosed`.
- GIVEN an empty or whitespace-only string WHEN parsed THEN the soup is empty.

### US-SOUP-002: Parse with limits and strictness
**AS A** service owner **I WANT** `SoupConfig` **SO THAT** I bound nesting and reject malformed input.
- GIVEN `max_depth = 2` and three nested divs WHEN `parse_with_config` THEN `Err(ParseError::MaxDepthExceeded { max_depth: 2, .. })`.

### US-SOUP-003: Navigate the tree
**AS A** library user **I WANT** parent, children, sibling and ancestor accessors **SO THAT** I move relative to a found element.
- GIVEN `<ul><li id=a><li id=b>` WHEN I call `next_sibling()` on `#a` THEN I get `#b`.

### US-SOUP-004: Extract content
**AS A** library user **I WANT** `text()`, `inner_html()`, `outer_html()`, `get(attr)` **SO THAT** I read element content.
- GIVEN `<div>Hello <b>World</b>!</div>` WHEN `text()` THEN `Hello World!`.

### US-SOUP-005: Parse fragments
**AS A** library user **I WANT** `parse_fragment` **SO THAT** a snippet is parsed in a context element without `html/body` wrappers.
- GIVEN `<div><p>x</p></div>` WHEN `parse_fragment` THEN the root is the `div` and has no parent.

### US-SOUP-006: Handle errors by type
**AS A** library user **I WANT** a single `Error` enum with `From` conversions **SO THAT** `?` works across parse, query and I/O.
- GIVEN an invalid selector WHEN `Error::from(QueryError)` THEN the variant is `Error::Query(_)`.

## 3. Functional Requirements

### FR-SOUP-001: Lenient parse
WHEN `Soup::parse(html)` is called, THE SYSTEM SHALL parse with `SoupConfig::default()` and never return an error: empty/whitespace-only input and any `ParseError` (including depth overflow) yield an empty `Soup`.
**Priority**: must
**Source**: `crates/scrape-core/src/soup.rs` (`Soup::parse`)
**Verified by**: `soup.rs::test_soup_parse_creates_document`, `test_soup_parse_empty_creates_empty_document`; `tests/parse_regressions.rs::test_adoption_agency_cannot_bypass_default_max_depth`; `tests/shared/test_cases.json` cases `parse_empty`, `parse_malformed`

### FR-SOUP-002: Configured parse returns a result
WHEN `Soup::parse_with_config(html, config)` is called, THE SYSTEM SHALL return `Ok(empty Soup)` for ASCII-whitespace-only input and otherwise `Ok(soup)` or the `ParseError` of the parser (depth, strict-mode malformed input).
**Priority**: must
**Source**: `soup.rs` (`parse_with_config`, `is_html_whitespace`)
**Verified by**: `tests/acceptance_271.rs::test_parse_with_config_blank_input_is_an_empty_document`, `test_parse_with_config_depth_exceeded_is_an_error_in_both_modes`, `test_parse_with_config_strict_stray_end_tag_is_malformed`, `test_parse_with_config_strict_accepts_well_formed_document`; `soup.rs::test_soup_parse_with_config`

### FR-SOUP-003: `SoupConfig` defaults and shape
WHEN `SoupConfig::default()` or `SoupConfig::builder().build()` is used, THE SYSTEM SHALL produce `max_depth = 512`, `max_attributes = 1024`, `max_extra_nodes = 100000`, `strict_mode = false`, `preserve_whitespace = false`, `include_comments = false`; the struct SHALL be `#[non_exhaustive]` with public fields and `Debug + Clone`.
**Priority**: must
**Source**: `soup.rs` (`SoupConfig`, `Default`)
**Verified by**: `soup.rs::test_soup_config_default`

### FR-SOUP-004: Builder
WHEN the builder setters `max_depth`, `max_attributes`, `max_extra_nodes`, `strict_mode`, `preserve_whitespace`, `include_comments` are chained, THE SYSTEM SHALL record the value of each and `build()` SHALL fall back to the default for unset options.
**Priority**: must
**Source**: `soup.rs` (`SoupConfigBuilder`)
**Verified by**: `soup.rs::test_soup_config_builder`; used across `tests/*.rs`

### FR-SOUP-005: Depth limit
WHEN nesting exceeds `max_depth` (including foster-parented and adoption-agency-restructured subtrees), THE SYSTEM SHALL fail configured parsing with `ParseError::MaxDepthExceeded` and the same limit SHALL apply to fragment parsing for every context element.
**Priority**: must
**Source**: `soup.rs` (`parse_with_config`, `parse_fragment_with_config`); `parser/` (not specified here)
**Verified by**: `tests/acceptance_271.rs` (`test_parse_with_config_foster_parented_depth_is_enforced`, `test_parse_fragment_with_config_depth_exceeded_is_an_error`); `tests/parse_regressions.rs::test_max_depth_boundary_*`; `tests/issue_327_331.rs::test_fragment_and_document_share_depth_limit`

### FR-SOUP-006: Strict mode
WHEN `strict_mode` is true, THE SYSTEM SHALL return a parse error for malformed input (for example a stray end tag, or a missing doctype per the changelog).
**Priority**: should
**Source**: `soup.rs`; `CHANGELOG.md` #321
**Verified by**: `tests/acceptance_271.rs::test_parse_with_config_strict_stray_end_tag_is_malformed`, `test_parse_with_config_strict_accepts_well_formed_document`

### FR-SOUP-007: Whitespace handling
WHEN `preserve_whitespace` is false, THE SYSTEM SHALL drop ASCII-whitespace-only text nodes but keep whitespace inside a text run (around character references, CRLF, foster-parented text, fragments); non-ASCII whitespace (NBSP etc.) SHALL be kept as content. WHEN true, whitespace-only text nodes are kept.
**Priority**: must
**Source**: `soup.rs` (config mapping); `parser/` (behavior)
**Verified by**: `tests/issue_322.rs` (all `test_*`), `tests/issue_batch_317.rs::test_non_ascii_space_*`, `text.rs::test_text_nodes_whitespace`

### FR-SOUP-008: Comments
WHEN `include_comments` is true, THE SYSTEM SHALL keep comment nodes (including before the root and after `</html>`) and serialize them; WHEN false they are dropped; a leading comment never becomes the document root; text content never depends on the flag.
**Priority**: must
**Source**: `soup.rs`; `serialize.rs` (`NodeKind::Comment`)
**Verified by**: `tests/issue_batch_317.rs::test_comments_after_root_are_kept`; `tests/parse_regressions.rs::test_leading_comment_does_not_become_root`; `tests/issue_322.rs::test_text_does_not_depend_on_include_comments`, `test_fragment_of_excluded_comment_has_no_root`; `serialize.rs::test_serialize_node_comment`

### FR-SOUP-009: Parse from file
WHEN `Soup::from_file(path)` is called, THE SYSTEM SHALL read the file as UTF-8 and parse it with the default configuration, returning `Error::Io` on a read failure and `Error::Parse` when the content exceeds a parser limit.
**Priority**: should
**Source**: `soup.rs` (`from_file`)
**Verified by**: `tests/accept_batch342_dom.rs::test_from_file_reports_a_parse_failure`

### FR-SOUP-010: Fragment parsing
WHEN `Soup::parse_fragment(html)` or `parse_fragment_with_context(html, context)` is called, THE SYSTEM SHALL parse in the context element (default `"body"`), make the first parsed element the root without `html/body` wrappers, and yield an empty `Soup` on blank input or any error.
**Priority**: must
**Source**: `soup.rs` (`parse_fragment`, `parse_fragment_with_context`)
**Verified by**: `tests/acceptance_269.rs`; `tests/issue_batch_317.rs::test_fragment_root_has_no_parent`; `tests/issue_327_331.rs::test_fragment_template_contents_are_serialized`; `parser/fragment.rs` tests

### FR-SOUP-011: Configured fragment parsing
WHEN `Soup::parse_fragment_with_config(html, context, config)` is called, THE SYSTEM SHALL return `Ok(empty Soup)` for blank input (not `ParseError::EmptyInput`, which `parse_fragment_impl` raises) and otherwise the fragment or the parse error.
**Priority**: must
**Source**: `soup.rs`; `parser/fragment.rs` (`parse_fragment_impl`)
**Verified by**: `tests/acceptance_271.rs::test_parse_fragment_with_config_depth_exceeded_is_an_error`; blank-input case: none found for the fragment variant

### FR-SOUP-012: Fragment root is finalized and parentless
WHEN a fragment is parsed, THE SYSTEM SHALL index the root before sealing, give it no hidden parent (`parent()` is `None`, `ancestors()` empty), and keep trailing comments when `include_comments` is set.
**Priority**: must
**Source**: `soup.rs`; `parser/` (finalization)
**Verified by**: `tests/acceptance_269.rs::test_parse_fragment_single_element_is_root_and_indexed`; `tests/issue_batch_317.rs::test_fragment_root_has_no_parent`

### FR-SOUP-013: `<template>` contents
WHEN a `<template>` element is serialized, THE SYSTEM SHALL emit its template contents as its children, while selectors, `text()` and `text_nodes()` SHALL not see them.
**Priority**: must
**Source**: `serialize.rs` (`serialize_inner_html` uses `doc.template_contents`); `query/find.rs`
**Verified by**: `tests/issue_327_331.rs` (`test_template_contents_are_serialized`, `test_template_contents_stay_out_of_selectors_and_text`, `test_nested_template_contents_are_kept`, `test_template_in_head_and_table_keeps_contents`, `test_template_outer_html_keeps_attributes_and_contents`)

### FR-SOUP-014: Soup query methods
WHEN `Soup::find`, `find_all`, `select` are called, THE SYSTEM SHALL delegate to `query::{find, find_all}` and wrap node ids as `Tag`; `select` SHALL be an alias of `find_all`; invalid selectors return `QueryError`.
**Priority**: must
**Source**: `soup.rs` (`find`, `find_all`, `select`)
**Verified by**: `soup.rs` tests `test_soup_find*`, `test_soup_select`, `test_soup_find_invalid_selector`; `tests/shared/test_cases.json` suites `selectors`, `navigation`

### FR-SOUP-015: Compiled queries on Soup
WHEN `find_compiled` / `select_compiled` are called, THE SYSTEM SHALL return `Option<Tag>` / `Vec<Tag>` infallibly.
**Priority**: must
**Source**: `soup.rs`
**Verified by**: `soup.rs::test_soup_find_compiled`, `test_soup_select_compiled`, `test_compiled_selector_reuse`

### FR-SOUP-016: Soup extraction helpers
WHEN `Soup::select_text(selector)` or `select_attr(selector, attr)` is called, THE SYSTEM SHALL return the `query::select_text`/`select_attr` results.
**Priority**: should
**Source**: `soup.rs`
**Verified by**: `query/extraction.rs` tests (functions); `Soup` delegation itself: none found

### FR-SOUP-017: Document accessors
WHEN `root()`, `document()` are called, THE SYSTEM SHALL return the root element as a `Tag` (None for an empty soup) and a reference to the sealed `Document`.
**Priority**: must
**Source**: `soup.rs`
**Verified by**: `soup.rs::test_soup_root`, `test_soup_parse_creates_document`

### FR-SOUP-018: Title
WHEN `Soup::title()` is called, THE SYSTEM SHALL return the text of the first HTML-namespace `title` element in document order, or `None` if there is none (SVG and `MathML` titles do not count).
**Priority**: should
**Source**: `soup.rs` (`title`)
**Verified by**: `soup.rs::test_soup_title`, `test_soup_title_missing`; shared fixtures (`title` assertions)

### FR-SOUP-019: Document text
WHEN `Soup::text()` is called, THE SYSTEM SHALL return the concatenation of all text nodes under the root (comments excluded, no separators), or an empty string for an empty soup.
**Priority**: must
**Source**: `soup.rs` (`text`); `serialize.rs::collect_text`
**Verified by**: `soup.rs::test_soup_text`; shared fixtures (`text` assertions)

### FR-SOUP-020: Document serialization
WHEN `Soup::to_html()` is called, THE SYSTEM SHALL return the root element's `outer_html()` (no DOCTYPE, since the DOM has no doctype node) or an empty string for an empty soup.
**Priority**: must
**Source**: `soup.rs` (`to_html`)
**Verified by**: `soup.rs::test_soup_to_html`, `test_soup_empty_to_html`; `tests/issue_327_331.rs::test_fragment_template_contents_are_serialized`

### FR-SOUP-021: Node-count preallocation
WHEN a document is parsed, THE SYSTEM SHALL estimate the arena capacity as `min(count of '<', len / 16).max(256)` and release unused capacity when more than a quarter is unused.
**Priority**: could
**Source**: `crates/scrape-core/src/soup.rs` (`estimate_node_count`)
**Verified by**: `soup.rs::test_estimate_node_count_*`

### FR-SOUP-022: `Tag` handle is total
WHEN `Tag::new(doc, id)` is called with any `NodeId` (including one from another document or out of range), THE SYSTEM SHALL return a handle whose accessors yield `None`/empty/`""` instead of panicking.
**Priority**: must
**Source**: `tag.rs` (`new`, all accessors use `Document::get`)
**Verified by**: `tests/acceptance_275.rs` (both tests)

### FR-SOUP-023: Tag identity and copying
WHEN two `Tag`s are compared, THE SYSTEM SHALL consider them equal only if they reference the same `Document` instance (pointer equality) and the same `NodeId`; `Tag` is `Copy`, `Debug`, `Eq`, and borrows the document.
**Priority**: must
**Source**: `tag.rs` (`PartialEq`)
**Verified by**: none found for cross-document inequality

### FR-SOUP-024: Name and attributes
WHEN `name()`, `get(attr)`, `has_attr(attr)`, `attrs()` are called, THE SYSTEM SHALL return the stored tag name, the attribute value, existence, and the full attribute map (`None` for non-elements). The name passed to `get` and `has_attr` is matched ignoring ASCII case on HTML elements and exactly on SVG, MathML and XML elements.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `tag.rs::test_tag_name`, `test_tag_get_attribute`, `test_tag_has_attr`, `test_tag_attrs`, `crates/scrape-core/tests/accept_447_dom.rs`

### FR-SOUP-025: Classes
WHEN `has_class(c)` or `classes()` is called, THE SYSTEM SHALL tokenize `class` on ASCII whitespace only and compare case-sensitively.
**Priority**: must
**Source**: `crates/scrape-core/src/tag.rs`
**Verified by**: `tag.rs::test_tag_has_class`, `test_tag_classes`; `tests/acceptance_274.rs::test_class_tokens_*`

### FR-SOUP-026: Text extraction
WHEN `text()` is called, THE SYSTEM SHALL return all descendant text concatenated (comments skipped); `text_into(buf)` SHALL append to `buf` without clearing it.
**Priority**: must
**Source**: `tag.rs` (`text`, `text_into`); `serialize.rs::collect_text`
**Verified by**: `tag.rs::test_tag_text*`, `test_text_into_*`

### FR-SOUP-027: HTML serialization
WHEN `inner_html()` / `outer_html()` is called, THE SYSTEM SHALL serialize children / the element via `serialize_inner_html` / `serialize_node`. A document from `parse_xml` is written as XML without a declaration, with explicit end tags, with tab, LF and CR in attribute values and CR in text written as character references; it need not equal the input byte for byte and MUST NOT be inserted into an HTML page.
**Priority**: must
**Source**: `tag.rs`; `serialize.rs`
**Verified by**: `tag.rs::test_tag_inner_html`, `test_tag_outer_html`, `test_tag_outer_html_with_attrs`, `crates/scrape-core/tests/accept_447_xml.rs`

### FR-SOUP-028: Parent and ancestors
WHEN `parent()`, `parents()`, `ancestors()` are called, THE SYSTEM SHALL yield only element nodes, nearest first; `ancestors()` SHALL equal `parents()`; the document/fragment root has none.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `tag.rs::test_tag_parent`, `test_parents`, `test_parents_empty_for_root`, `test_ancestors_alias`; `tests/navigation.rs::navigation_chain_parent_to_root`

### FR-SOUP-029: Children and descendants
WHEN `children()` / `descendants()` are called, THE SYSTEM SHALL yield only element nodes in document order (text and comments skipped); `descendants` excludes the tag itself.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `tag.rs::test_tag_children`; `tests/navigation.rs::navigation_with_mixed_content`, `navigation_wide_siblings`, `navigation_deeply_nested`

### FR-SOUP-030: Siblings
WHEN `next_sibling`, `prev_sibling`, `next_siblings`, `prev_siblings`, `siblings` are called, THE SYSTEM SHALL yield element siblings only; `siblings` excludes the tag itself; `prev_siblings` yields nearest first.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `tag.rs::test_tag_next_sibling`, `test_tag_prev_sibling`, `test_next_siblings*`, `test_prev_siblings*`, `test_siblings*`

### FR-SOUP-031: `closest`
WHEN `closest(selector)` is called, THE SYSTEM SHALL return the nearest ancestor element (excluding the tag itself) matching the selector, `Ok(None)` if none, `Err` for an invalid selector.
**Priority**: must
**Source**: `tag.rs` (`closest`)
**Verified by**: `tag.rs::test_closest_basic`, `test_closest_not_found`, `test_closest_invalid_selector`, `test_closest_does_not_match_self`; `tests/navigation.rs::closest_finds_nested_ancestor`, `closest_with_complex_selector`

### FR-SOUP-032: Scoped queries on Tag
WHEN `Tag::find`, `find_all`, `select`, `find_compiled`, `select_compiled`, `select_text`, `select_attr` are called, THE SYSTEM SHALL search the proper descendants of the tag using `query::*_within`.
**Priority**: must
**Source**: `tag.rs`
**Verified by**: `tag.rs::test_tag_find_within`, `test_tag_find_all_within`, `test_tag_find_compiled`, `test_tag_select_compiled`; shared fixtures suite `scoped_queries`

### FR-SOUP-033: Text nodes
WHEN `text_nodes()` is called, THE SYSTEM SHALL return a `TextNodesIter` over descendant text in document order.
**Priority**: should
**Source**: `tag.rs`; `query/text.rs`
**Verified by**: `query/text.rs` tests; `tests/acceptance_275.rs`

### FR-SOUP-034: Direct-child filters
WHEN `children_by_name(name)` is called, THE SYSTEM SHALL yield direct element children whose tag equals `name` ASCII case-insensitively; `children_by_class(class)` SHALL yield direct children whose `class` contains the exact token (case-sensitive).
**Priority**: should
**Source**: `tag.rs`
**Verified by**: `tag.rs::test_children_by_name*`, `test_children_by_class*`

### FR-SOUP-035: Serialization functions
WHEN `serialize_node(doc, id, buf)` is called, THE SYSTEM SHALL append `<name attr="escaped">children</name>` for elements (void elements without end tag and without a closing slash), text nodes escaped, except as children of the HTML elements `script`, `style`, `xmp`, `iframe`, `noembed`, `noframes`, `plaintext` and `noscript`, where they are written verbatim, `<!--content-->` for comments, and nothing for unknown ids; `serialize_inner_html` SHALL do the same for children (template contents for templates); `collect_text` SHALL append all descendant text, skipping comments.
**Priority**: must
**Source**: `serialize.rs`
**Verified by**: `serialize.rs` tests `test_serialize_node_*`, `test_serialize_inner_html`, `test_collect_text_*`

### FR-SOUP-036: `HtmlSerializer` trait
WHEN a type implements `HtmlSerializer`, THE SYSTEM SHALL provide `serialize_html`, `serialize_inner`, `extract_text` as owned-string defaults over the required `*_into` methods; `Tag` SHALL implement it by delegating to `serialize_node`, `serialize_inner_html`, `collect_text`.
**Priority**: should
**Source**: `serialize.rs`
**Verified by**: `serialize.rs` tests (trait-level assertions); `tag.rs::test_*_html` indirectly

### FR-SOUP-037: Escaping utilities
WHEN `escape_text(s)` is called, THE SYSTEM SHALL replace `& < >`; `escape_attr(s)` SHALL replace `& " < >`; both SHALL return `Cow::Borrowed` when nothing needs escaping.
**Priority**: must
**Source**: `utils.rs`
**Verified by**: `utils.rs::test_escape_text_*`, `test_escape_attr_*`; `tag.rs::test_escape_text`

### FR-SOUP-038: Void elements
WHEN `is_void_element(name)` is called, THE SYSTEM SHALL return true exactly for the lowercase names `area base br col embed hr img input link meta param source track wbr`.
**Priority**: must
**Source**: `utils.rs`
**Verified by**: `utils.rs::test_is_void_element_true`, `test_is_void_element_false`; `tag.rs::test_void_element_serialization`

### FR-SOUP-039: Error enum
WHEN an operation fails, THE SYSTEM SHALL report `Error` (`#[non_exhaustive]`, `thiserror`) with variants `Parse`, `Query`, `Io` and, with feature `streaming`, `InvalidStreamingState`, `HandlerError` (errors returned by handlers), `Streaming(StreamingFailure)` and `StreamingMemoryLimit { max_memory }`. There are no `NotFound`, `AttributeNotFound` or `StreamingSelectorError` variants.
**Priority**: must
**Source**: `crates/scrape-core/src/error.rs`
**Verified by**: `error.rs::test_error_display`; `tests/acceptance_273.rs`; `tests/issue_batch_317.rs::test_query_error_converts_into_error`

### FR-SOUP-040: Error constructors
THE SYSTEM SHALL provide the feature-gated constructors `Error::invalid_streaming_state` and `Error::handler_error`.
**Priority**: should
**Source**: `crates/scrape-core/src/error.rs`
**Verified by**: none found

### FR-SOUP-041: Source positions
WHEN `SourcePosition`, `SourceSpan` and `SpanContext` are used, THE SYSTEM SHALL provide 1-indexed line/column plus byte offset, `SourceSpan::len`/`is_empty` (saturating), `SpanContext::from_source` (line text, columns, multi-line spans end at the line end) and `format_highlight` (gutter plus caret line, at least one caret).
**Priority**: should
**Source**: `error.rs`
**Verified by**: `error.rs::test_source_position_creation`, `test_source_span_*`, `test_span_context_*`

### FR-SOUP-042: Public export surface
WHEN the crate is consumed, THE SYSTEM SHALL export at the root `Soup`, `SoupConfig`, `SoupConfigBuilder`, `Tag`, `TextOptions`, `Error`, `Result`, the source position types, the parser, query, serialization and escaping items, the streaming types (feature `streaming`) and `DecodeOptions`, `EncodingReport`, `EncodingSource` (feature `encoding`). There is no `simd` module.
**Priority**: must
**Source**: `crates/scrape-core/src/lib.rs`
**Verified by**: compile-time use in `tests/*.rs`, doc-tests in `lib.rs`

### FR-SOUP-043: Shared cross-binding fixtures
WHEN the Rust test suite runs, THE SYSTEM SHALL execute `tests/shared/test_cases.json` (5 suites: parsing 6, selectors 13, navigation 7, content_extraction 7, scoped_queries 3; 36 cases) through `Soup`, the same file that the Python and WASM suites load.
**Priority**: must
**Source**: `tests/integration/mod.rs` (registered as `[[test]] name = "integration"` in `crates/scrape-core/Cargo.toml`); `tests/shared/test_cases.json`
**Verified by**: `tests/integration/mod.rs` tests `test_parsing_suite`, `test_selectors_suite`, `test_navigation_suite`, `test_content_extraction_suite`, `test_scoped_queries_suite`, `test_json_version`

### FR-SOUP-044: Text with options
WHEN `Soup::text_with` or `Tag::text_with` is called with `TextOptions::new().separator(s).strip(b)` THE SYSTEM SHALL join the text pieces (maximal runs of sibling text nodes separated only by comments) with the separator, adding none at either end, and with `strip` SHALL trim Unicode whitespace and leave no empty piece. Default options equal `text()`; the cost is linear in subtree plus output.
**Priority**: must
**Source**: `crates/scrape-core/src/text.rs`
**Verified by**: `crates/scrape-core/tests/accept_365.rs`, `tests/shared/io_cases.json`

### FR-SOUP-045: Byte input with encoding detection
WHERE feature `encoding` is enabled (off by default, part of `full`), WHEN `Soup::parse_bytes(bytes, &DecodeOptions, config)` is called THE SYSTEM SHALL choose the encoding as BOM, then caller label, then `meta` in the first 1024 bytes, then fallback (default: UTF-8 if valid, else windows-1252), ignore unknown labels, exclude the BOM, replace malformed input with U+FFFD and report `EncodingReport { name, source, had_replacements }`. It fails only as string parsing does.
**Priority**: must
**Source**: `crates/scrape-core/src/encoding/`
**Verified by**: `crates/scrape-core/tests/accept_364.rs`, `tests/shared/io_cases.json`

### FR-SOUP-046: Fragment from bytes
WHERE feature `encoding` is enabled, WHEN `Soup::parse_fragment_bytes(bytes, options, context, config)` is called THE SYSTEM SHALL return the document `parse_fragment_with_config` builds from the decoded text, with the `EncodingReport`, choosing the encoding as `parse_bytes` does.
**Priority**: must
**Source**: `crates/scrape-core/src/soup.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_bytes.rs`

## 4. Non-Functional Requirements

### NFR-PERF-SOUP-001: Zero-copy borrowed handles
`Tag` SHALL be a two-word `Copy` value (`&Document`, `NodeId`); text and HTML are produced into caller-provided buffers where available (`text_into`, `*_into`). **Verified by**: `tag.rs::test_text_into_*`; `test_text_into_no_allocations_on_reuse`.

### NFR-PERF-SOUP-002: Linear class scans
`has_class` SHALL not take quadratic time on large class attributes. **Verified by**: changelog #321; no dedicated test found.

### NFR-PERF-SOUP-003: Linear parsing of long line-break runs
**Verified by**: `tests/issue_322.rs::test_long_line_break_runs_parse_in_linear_time`.

### NFR-REL-SOUP-001: No panics on foreign node ids
**Verified by**: `tests/acceptance_275.rs`.

### NFR-REL-SOUP-002: No recursion over the tree
`serialize_node`, `serialize_inner_html` and `collect_text` SHALL use an explicit stack, so any depth the parser accepts can be serialized. **Verified by**: `tests/accept_batch342_deep.rs`.

### NFR-SEC-SOUP-001: Output escaping
Text and attribute values SHALL be escaped on serialization (`& < >`, and `"` in attributes), except text inside raw-text elements (FR-SOUP-035). **Verified by**: `utils.rs` tests, `tests/accept_batch342_dom.rs`.

### NFR-SEC-SOUP-002: No unsafe, no secrets, no cryptography
`unsafe_code = "deny"`; no PQC-relevant code in this capability. **Verified by**: `Cargo.toml` lints.

### NFR-COM-SOUP-001: Forward-compatible API
`Error`, `SoupConfig` and `QueryError` are `#[non_exhaustive]`; breaking changes are recorded in `CHANGELOG.md` (e.g. `Error::InvalidSelector` -> `Error::Query`, #333). **Verified by**: declarations; changelog.

### NFR-USE-SOUP-001: Documented API
Every public item carries rustdoc and non-trivial APIs carry doc-tests (`missing_docs = "warn"`). **Verified by**: doc-tests in `soup.rs`, `tag.rs`, `lib.rs`.

### NFR-POR-SOUP-001: Platform neutrality
The capability compiles for native and `wasm32` targets (no filesystem use except `Soup::from_file`). **Verified by**: CI WASM job (not re-read).

### NFR-MNT-SOUP-001: Lint hygiene
Warning-free under workspace pedantic/nursery clippy; suppression only through `#[expect(.., reason)]` (`soup.rs`). **Verified by**: CI lint tasks.

## 5. Data Model

| Type | Definition | Notes |
|------|-----------|-------|
| `Soup { document: Document }` | owner of the sealed DOM | `Debug`; not `Clone` |
| `SoupConfig { max_depth: usize, max_attributes: usize, max_extra_nodes: usize, strict_mode: bool, preserve_whitespace: bool, include_comments: bool }` | `#[non_exhaustive]`, `Clone`, `Debug`, `Default` | passed to the parser as is |
| `SoupConfigBuilder` | wraps a `SoupConfig` | `Debug + Default`; exported at the crate root |
| `Tag<'a> { doc: &'a Document, id: NodeId }` | `Copy`, `Eq` | |
| `Error` | see FR-SOUP-039 | |
| `SourcePosition { line, column, offset }`, `SourceSpan { start, end }`, `SpanContext { line_text, line_number, column_start, column_end }` | `Copy`/`Clone` | `SourcePosition` is 1-indexed |
| `HtmlSerializer` | trait with 3 required `*_into` and 3 provided methods | implemented for `Tag` |
| Attributes | `Attributes` in `NodeKind::Element` | unique names, source order |

## 6. Edge Cases and Error Handling

| Case | Behavior | Evidence |
|------|----------|----------|
| Empty or ASCII-whitespace-only input | empty `Soup` (`root()` None, `to_html()` "") | `soup.rs` tests, `acceptance_271` |
| Only non-ASCII whitespace input | parsed, not empty | `issue_batch_317::test_non_ascii_space_only_input_is_not_empty` |
| Depth overflow with `Soup::parse` | silently empty `Soup` | `Soup::parse` rustdoc; `parse_regressions` |
| Depth overflow with `parse_with_config` | `Err(ParseError::MaxDepthExceeded)` | `acceptance_271` |
| Strict mode malformed | `Err` | `acceptance_271` |
| Missing file in `from_file` | `Err(Error::Io)` | none found |
| Depth overflow in `from_file` | `Err(Error::Parse)` | `accept_batch342_dom` |
| Invalid selector | `Err(QueryError::InvalidSelector)` | `soup.rs` tests |
| Tag from another document / out-of-range id | empty accessors | `acceptance_275` |
| Void element | no end tag | `serialize.rs`, `utils.rs` |
| `<template>` | contents serialized, not queryable | `issue_327_331` |
| Comment between elements without `include_comments` | dropped | `text.rs::test_text_nodes_skips_comments` (with flag on) |
| Fragment with excluded comment only | no root | `issue_322` |
| Attribute with `"` or `&` | escaped in output | `utils.rs` tests |
| Uppercase element name in HTML | name as stored by parser (lowercase) | `tag.rs::test_children_by_name_case_insensitive` |

## 7. Success Criteria

- SC-SOUP-001: `Soup::parse` never panics or errors for any `&str`.
- SC-SOUP-002: `parse_with_config` surfaces every parse failure as a typed `ParseError` and never yields a root violating `max_depth`.
- SC-SOUP-003: Navigation iterators only yield element `Tag`s.
- SC-SOUP-004: The shared fixture suite passes identically in Rust, Python and WASM.
- SC-SOUP-005: `Tag` accessors are total over arbitrary `NodeId`s.
- SC-SOUP-006: Round-trip: `outer_html()` of a parsed element re-parses to an equivalent tree (not asserted by any test; see T-SOUP-031).

## 8. Agent Boundaries

**Always**
- Keep `Soup::parse`/`parse_fragment` infallible; fallible behavior belongs in `*_with_config`.
- Record breaking changes in `CHANGELOG.md`; keep `Error` and `SoupConfig` `non_exhaustive`.
- Keep `Tag` accessors total and non-panicking.

**Ask first**
- Changing `closest` to include the element itself, or making navigation include text nodes.
- Serialization format changes (attribute order, doctype, raw-text escaping).
- Adding `Soup::from_file` configuration or changing its leniency.

**Never**
- Add document mutation to `Soup`/`Tag` (the DOM is sealed).
- Use `unwrap`/`expect` or `#[allow]` outside tests.
- Make bindings depend on each other; bindings depend only on `scrape-core`.

## 9. Open Questions

> [!question] `Soup::to_html` omits the DOCTYPE and is the root's outer HTML
> Parsing `<!DOCTYPE html><p>x</p>` and calling `to_html()` yields `<html>...</html>` without the doctype; README/docs may suggest a full-document round trip. [NEEDS CLARIFICATION: is dropping the doctype intended given that strict mode "rejects a document without `<!DOCTYPE html>`" per the changelog?] Severity: low.

> [!question] `closest` excludes the element itself
> DOM `Element.closest` and BeautifulSoup `find_parent` semantics differ: here `closest` starts at the parent (test `test_closest_does_not_match_self`). The rustdoc example does not state this. Severity: low (documentation).

> [!question] `Soup::parse` hides errors
> Depth overflow silently produces an empty document with `Soup::parse`; `from_file` and the batch function report it. Severity: low.

> [!question] Duplicate and stale docs
> `lib.rs` says "Full CSS selector support", but some selectors are rejected ([[../query/spec#FR-QRY-006]]). Severity: low.

> [!question] `ancestors()` duplicates `parents()`
> Two names for one behavior (`tag.rs`). Intentional alias for BeautifulSoup parity, but undocumented in the changelog. Severity: low.

> [!question] Missing tests
> `from_file`, `parse_fragment_with_context` with non-body contexts and blank input for `parse_fragment_with_config`, `Tag` cross-document inequality, `Soup::select_text/select_attr`, `HtmlSerializer` provided methods, and `Tag::children_by_class` have no direct test. Severity: low.

## 10. See Also

- [[plan]], [[tasks]]
- [[../query/spec]]
- [[../product/SRS]]
- `book/src/basics/parsing.md`, `book/src/intermediate/selectors.md`, `book/src/getting-started/concepts.md`
- `CHANGELOG.md` `[0.3.0]` (#321, #333, #336)
