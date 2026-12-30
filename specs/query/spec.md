---
tags: [sdd, spec, query]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[../product/SRS]]", "[[../soup-api/spec]]"]
---

# Query Engine Specification

> [!note]
> Reverse-engineered from the code in `crates/scrape-core/src/query/` (version 0.3.0, `[0.3.0]` changelog applied). Where code and docs disagree, the code wins and the disagreement is listed in section 9.

## 1. Overview

### Problem

Consumers of `scrape-core` need to locate elements in an arena DOM by CSS selector (and by BeautifulSoup-style attribute filter), repeatedly and cheaply, with errors that distinguish "no match" from "invalid selector". The DOM is not a browser DOM, so the generic `selectors` crate must be adapted to it.

### Goal

Provide in `scrape_core::query`:

- selector parsing and compilation on top of Mozilla's `selectors` 0.44 and `cssparser` 0.38 (`selector.rs`, `compiled.rs`);
- document-wide and scoped matching (`find.rs`) with an index fast path for plain `#id` and `.class`;
- text and attribute extraction by selector (`extraction.rs`);
- an attribute `Filter` (`filter.rs`);
- selector introspection: `explain`, `Specificity`, `OptimizationHint` (`explain.rs`, `specificity.rs`);
- a text-node iterator (`text.rs`);
- the `QueryError` type (`error.rs`).

### Out of Scope

- The high-level `Soup`/`Tag` wrappers (see [[../soup-api/spec]]).
- DOM arena, index construction and typestate (`dom/`), HTML parsing (`parser/`).
- Streaming selectors (`streaming/`, `lol_html`), batch processing (`parallel/`).
- Pseudo-elements and nested `:has()` (rejected, see FR-QRY-006).
- Selector mutation or DOM mutation.

## 2. User Stories

### US-QRY-001: Find elements by CSS selector
**AS A** library user **I WANT** to query a parsed document with a CSS selector **SO THAT** I extract data without walking the tree.
- GIVEN a parsed document WHEN I call `find_all(doc, "ul > li.item")` THEN I receive the matching `NodeId`s in document order.
- GIVEN a valid selector with no match WHEN I call `find` THEN I receive `Ok(None)`.

### US-QRY-002: Distinguish invalid selectors from empty results
**AS A** library user **I WANT** a typed error for a malformed selector **SO THAT** I do not confuse a typo with "not found".
- GIVEN the selector `[` WHEN I call `find` THEN I receive `Err(QueryError::InvalidSelector { .. })`.

### US-QRY-003: Reuse a compiled selector
**AS A** scraper author **I WANT** to compile a selector once **SO THAT** repeated queries across many documents skip re-parsing.
- GIVEN `CompiledSelector::compile("li")` WHEN applied to two different documents THEN each returns its own matches.

### US-QRY-004: Query inside a subtree
**AS A** library user **I WANT** to search below a given element **SO THAT** I scope results to a container.
- GIVEN `div#b` as scope WHEN I call `find_all_within(doc, scope, "li")` THEN only descendants of `div#b` are returned.

### US-QRY-005: Extract text and attributes in one call
**AS A** library user **I WANT** `select_text` / `select_attr` **SO THAT** I get strings directly.
- GIVEN `<a href=/a>A</a><a>B</a>` WHEN I call `select_attr(doc, "a", "href")` THEN I get `[Some("/a"), None]`.

### US-QRY-006: Filter by attributes without CSS
**AS A** BeautifulSoup user **I WANT** a `Filter` builder **SO THAT** I express tag/class/id/attribute criteria programmatically.
- GIVEN `Filter::new().tag("div").class("item")` WHEN `find_by_filter` runs THEN all matching elements are returned.

### US-QRY-007: Understand a selector
**AS A** developer **I WANT** `explain(selector)` **SO THAT** I see specificity, description and performance hints.
- GIVEN `#id .class tag` WHEN explained THEN specificity is `(1, 1, 1)`.

## 3. Functional Requirements

### FR-QRY-001: Compile a selector string
WHEN a caller invokes `CompiledSelector::compile(s)` or `compile_selector(s)` with valid CSS selector syntax, THE SYSTEM SHALL return a `CompiledSelector` holding the parsed `SelectorList<ScrapeSelector>` and the original string.
**Priority**: must
**Source**: `crates/scrape-core/src/query/compiled.rs` (`CompiledSelector::compile`, `compile_selector`)
**Verified by**: `compiled.rs` tests `test_compile_valid_selector`, `test_compile_selector_function`, `test_selector_list_accessor`

### FR-QRY-002: Report invalid selectors as a typed error
WHEN the selector string cannot be parsed, THE SYSTEM SHALL return `QueryError::InvalidSelector` with a span: line and column are 1-based, columns in UTF-16 units, offsets in bytes from 0. The span SHALL cover the offending token and be empty at the end of the input; an error inside `[...]` or a functional pseudo-class covers that whole construct, except that an unsupported name inside it is covered alone. `Display` is `invalid selector at line L, column C: <reason>`; the reason is this crate's own wording, meant for people and not stable.
**Priority**: must
**Source**: `crates/scrape-core/src/query/selector.rs` (`parse_selector`); `query/error.rs`
**Verified by**: `compiled.rs::test_compile_invalid_selector_returns_error`; `tests/phase19_edge_cases.rs` (`test_empty_selector_error`, `test_malformed_bracket_selector`, `test_invalid_pseudo_class`, `test_invalid_combinator_sequence`); `tests/acceptance_274.rs::test_find_invalid_identifier_is_an_error`, `crates/scrape-core/tests/accept_447_selectors.rs`

### FR-QRY-003: Expose the original selector text and be cloneable
WHEN a caller reads `CompiledSelector::source()`, THE SYSTEM SHALL return the exact string passed to `compile`; `CompiledSelector` SHALL be `Clone` and `Debug` and usable against any number of documents.
**Priority**: must
**Source**: `query/compiled.rs`
**Verified by**: `compiled.rs::test_clone`; `soup.rs::test_compiled_selector_reuse`

### FR-QRY-004: Supported selector grammar
WHEN a selector uses type, universal, class, id or attribute selectors (with the `i` flag), the four combinators, selector lists, structural pseudo-classes, `:scope`, `:link`, `:any-link`, `:not()`, `:has()`, `:is()`, `:where()`, `:nth-child(.. of S)`, `:nth-last-child(.. of S)`, the form-state pseudo-classes, `:lang()` or `:-scrape-contains()`, THE SYSTEM SHALL compile and match it, with the same result in Rust, the CLI and all bindings.
**Priority**: must
**Source**: `crates/scrape-core/src/query/`
**Verified by**: `crates/scrape-core/tests/accept_363.rs`, `accept_370.rs`, `accept_371.rs`, `tests/shared/test_cases.json`

### FR-QRY-005: `:link` and `:any-link`
WHEN a selector contains `:link` or `:any-link`, THE SYSTEM SHALL match only `a`, `area` or `link` elements of HTML, SVG or MathML that carry an `href` attribute; XML elements never match.
**Priority**: should
**Source**: `query/selector.rs` (`NonTSPseudoClass`, `match_non_ts_pseudo_class`, `is_link`)
**Verified by**: none found

### FR-QRY-006: Reject unsupported extensions
WHEN a selector uses an unknown pseudo-class, any pseudo-element, `::slotted`, `::part`, a nested `:has()` or an invalid argument inside `:has()`, `:is()`, `:where()` or `of S` (the lists are not forgiving), THE SYSTEM SHALL fail with `QueryError::InvalidSelector`.
**Priority**: must
**Source**: `crates/scrape-core/src/query/selector.rs`
**Verified by**: `tests/phase19_edge_cases.rs::test_invalid_pseudo_class` (unknown name only). `:is/:where/:has` rejection: none found (derived from `selectors` 0.44 trait defaults).

### FR-QRY-007: Type names match case-insensitively
WHEN a type selector is matched, THE SYSTEM SHALL compare it to the element name with ASCII case folding; selector-side names are lowercased at parse time (`CssLocalName`).
**Priority**: must
**Source**: `query/selector.rs` (`css_newtype!(CssLocalName)`, `has_local_name`, `is_same_type`)
**Verified by**: none found for selector matching (`filter.rs::test_filter_matches_tag_case_insensitive` covers `Filter` only)

### FR-QRY-008: Attribute names case-insensitive, values per operator
WHEN an attribute selector is evaluated, THE SYSTEM SHALL locate the attribute by ASCII case-insensitive name, ignore namespace constraints, and evaluate the operator through `AttrSelectorOperation::eval_str` (value case rules, including the `i` flag, are those of the `selectors` crate).
**Priority**: must
**Source**: `query/selector.rs` (`attr_matches`)
**Verified by**: `selector.rs` tests `test_match_attribute_*` (value operators); name case-insensitivity: none found

### FR-QRY-009: Class and ID matching is case-sensitive
WHEN `.class` or `#id` is matched by the full matcher, THE SYSTEM SHALL compare case-sensitively as written (document quirks mode is always `NoQuirks`), and SHALL split the `class` attribute on ASCII whitespace only.
**Priority**: must
**Source**: `query/selector.rs` (`has_id`, `has_class`, `CssString`, `QuirksMode::NoQuirks`)
**Verified by**: `find.rs::test_full_matcher_preserves_id_and_class_case`; `tests/acceptance_274.rs::test_class_tokens_split_on_ascii_whitespace_only`, `test_class_tokens_non_ascii_whitespace_is_part_of_the_token`

### FR-QRY-010: Namespaces are ignored
WHEN a namespace constraint appears in a selector, THE SYSTEM SHALL treat every element as matching it (`has_namespace` returns `true`; `is_html_element_in_html_document` returns `true`).
**Priority**: could
**Source**: `query/selector.rs` (`has_namespace`, `attr_matches`)
**Verified by**: none found

### FR-QRY-011: `:empty` ignores whitespace and comments
WHEN `:empty` is evaluated, THE SYSTEM SHALL treat an element as empty if it has no element children and every text child is ASCII-whitespace-only (`is_html_whitespace`); comments are ignored; non-ASCII whitespace counts as content.
**Priority**: must
**Source**: `query/selector.rs` (`is_empty`); `parser/mod.rs::is_html_whitespace`
**Verified by**: `selector.rs::test_element_is_empty`; `tests/issue_batch_317.rs::test_non_ascii_space_only_cell_is_kept_and_not_empty`

### FR-QRY-012: `:root`
WHEN `:root` is evaluated, THE SYSTEM SHALL match an element named `html` that has no parent element.
**Priority**: should
**Source**: `query/selector.rs` (`is_root`)
**Verified by**: none found

### FR-QRY-013: `find` returns the first match in document order
WHEN `find(doc, selector)` is called, THE SYSTEM SHALL return `Ok(Some(id))` for the earliest matching element (root checked first, then descendants in pre-order), `Ok(None)` if there is none, and `Err` for an invalid selector.
**Priority**: must
**Source**: `query/find.rs` (`find`, `scan`, `matching`)
**Verified by**: `find.rs` tests `test_find_by_tag`, `test_find_returns_none_when_not_found`, `test_find_invalid_selector`, `test_find_returns_first_match`, `test_find_empty_document`

### FR-QRY-014: `find_all` returns all matches in document order
WHEN `find_all(doc, selector)` is called, THE SYSTEM SHALL return every matching element exactly once in document order, including the root element if it matches, and an empty vector for no match or an empty document.
**Priority**: must
**Source**: `query/find.rs` (`find_all`, `scan`, `matching`)
**Verified by**: `find.rs` tests `test_find_all_by_tag`, `test_find_all_preserves_order`, `test_find_all_empty_document`, `test_find_all_multiple_selectors`, `test_find_universal_selector`

### FR-QRY-015: Indexed fast path for plain `#id` and `.class`
WHEN the whole selector string is `#` or `.` followed by a plain identifier (ASCII letters, digits, `-`, `_`, any non-ASCII char; optional single leading `-`; first char not a digit; no escapes, spaces or combinators), THE SYSTEM SHALL answer `find`/`find_all` from `DocumentIndex` without parsing the selector.
**Priority**: must
**Source**: `query/find.rs` (`Lookup::of`, `is_plain_identifier`)
**Verified by**: `find.rs::test_is_plain_identifier`, `test_fast_path_id_selector`, `test_fast_path_class_selector_find`, `test_fast_path_class_selector_find_all`, `test_fast_path_unicode_selectors`, `test_fast_path_very_long_selector`, `test_fast_path_on_manually_built_document`

### FR-QRY-016: Fast path equals the full matcher
WHEN a fast-path selector is used, THE SYSTEM SHALL return exactly what the full matcher returns: all duplicate IDs in document order, an element with a repeated class token once, no `<template>` contents, and foster-parented elements in document order.
**Priority**: must
**Source**: `query/find.rs`; `dom/index.rs` (`get_by_id`, `get_all_by_id`, `get_by_class`)
**Verified by**: `tests/acceptance_274.rs::test_find_all_duplicate_id_returns_all_in_document_order`, `test_find_all_repeated_class_token_returns_element_once`, `test_find_all_template_contents_are_not_matched`, `test_find_all_foster_parented_elements_keep_document_order`; `find.rs::test_fast_path_vs_fallback_consistency`

### FR-QRY-017: Non-plain identifiers fall back to full parsing
WHEN a selector such as `#123`, `.123`, `#foo\@bar`, `.a\:b`, `#a.b` or `a#b` is used, THE SYSTEM SHALL not use the index: invalid identifiers yield `InvalidSelector`, escaped identifiers match the unescaped attribute value.
**Priority**: must
**Source**: `query/find.rs` (`is_plain_identifier`, fallback branch)
**Verified by**: `tests/acceptance_274.rs::test_find_invalid_identifier_is_an_error`, `test_find_escaped_identifier_matches_unescaped_value`; `find.rs::test_fast_path_special_chars_in_selector`, `test_complex_selector_fallback`

### FR-QRY-018: Scoped search covers descendants only
WHEN `find_within`, `find_all_within` (or the `_compiled` variants) is called with a scope node, THE SYSTEM SHALL test only the proper descendants of the scope (never the scope itself), in document order, using the full matcher (no index fast path).
**Priority**: must
**Source**: `query/find.rs` (`find_within`, `find_all_within`, `scan_within`)
**Verified by**: `find.rs::test_find_within_scope`, `test_find_all_within_scope`; `tests/shared/test_cases.json` suite `scoped_queries`

### FR-QRY-019: Scoped matching sees the whole document
WHEN a selector is evaluated in a scoped search, THE SYSTEM SHALL evaluate it against the full tree, so ancestors outside the scope may satisfy parts of the selector (browser `querySelectorAll` semantics), and SHALL bind `:scope` to the scope element. In a document-wide search `:scope` is the root element.
**Priority**: should
**Source**: `query/find.rs` (`scan_within`); `query/selector.rs` (`matches_selector_with_caches`)
**Verified by**: `tests/accept_batch342_query.rs::test_tag_queries_bind_scope_to_the_start_element`, `test_tag_compiled_queries_bind_scope_to_the_start_element`

### FR-QRY-020: Compiled-selector search
WHEN `find_compiled`, `find_all_compiled`, `find_within_compiled`, `find_all_within_compiled` are called, THE SYSTEM SHALL return what their string counterparts return, without a parse error path. A document-wide compiled search for a plain `#id` or `.class` SHALL use `DocumentIndex` (classified once by `compile`).
**Priority**: must
**Source**: `query/find.rs`
**Verified by**: `soup.rs::test_soup_find_compiled`, `test_soup_select_compiled`; `tag.rs::test_tag_find_compiled`, `test_tag_select_compiled`; doc-tests in `find.rs`

### FR-QRY-021: Per-search selector caches
WHEN a search iterates many elements, THE SYSTEM SHALL create one `SelectorCaches` per search call and reuse it across all elements.
**Priority**: should
**Source**: `query/find.rs`; `query/selector.rs` (`matches_selector_with_caches`)
**Verified by**: `selector.rs::test_matches_selector_with_caches`

### FR-QRY-022: Extract text by selector
WHEN `select_text(doc, selector)` or `select_text_within(doc, scope, selector)` is called, THE SYSTEM SHALL return, for each match in document order, the concatenation of all descendant text nodes (comments skipped, no whitespace normalization beyond what the parser kept).
**Priority**: must
**Source**: `query/extraction.rs` (`select_text`, `select_text_within`, `extract_text`)
**Verified by**: `extraction.rs` tests `test_select_text_*`, `test_select_text_within`

### FR-QRY-023: Extract attributes by selector
WHEN `select_attr(doc, selector, attr)` or `select_attr_within` is called, THE SYSTEM SHALL return one `Option<String>` per match, `Some(value)` if the element has the attribute and `None` otherwise. The name is looked up ignoring ASCII case on HTML elements and exactly on SVG, MathML and XML elements.
**Priority**: must
**Source**: `query/extraction.rs` (`select_attr`, `select_attr_within`, `extract_attr`)
**Verified by**: `extraction.rs` tests `test_select_attr_*`, `test_select_attr_within`, `crates/scrape-core/tests/accept_447_dom.rs`

### FR-QRY-024: Extraction propagates selector errors
WHEN the selector passed to an extraction function is invalid, THE SYSTEM SHALL return `Err(QueryError::InvalidSelector)`; when nothing matches it SHALL return `Ok(vec![])`.
**Priority**: must
**Source**: `query/extraction.rs`
**Verified by**: `extraction.rs::test_select_text_invalid_selector`, `test_select_attr_invalid_selector`, `test_select_text_no_matches`, `test_select_attr_no_matches`

### FR-QRY-025: `Filter` builder
WHEN a caller chains `Filter::new().tag(..).class(..).id(..).has_attr(..).attr(..)`, THE SYSTEM SHALL accumulate the criteria: the tag is lowercased, classes are appended (all required), a later `id` replaces an earlier one, and attribute entries are keyed by name (a later entry for the same name replaces the earlier).
**Priority**: must
**Source**: `query/filter.rs` (`Filter`)
**Verified by**: `filter.rs` tests `test_filter_new`, `test_filter_tag`, `test_filter_class`, `test_filter_id`, `test_filter_has_attr`, `test_filter_attr`, `test_filter_equality`, `test_filter_clone`

### FR-QRY-026: `Filter::matches` semantics
WHEN `Filter::matches(doc, id)` is called, THE SYSTEM SHALL return `true` only for element nodes where: the tag equals (ASCII case-insensitive) the tag criterion; the `id` attribute equals the id criterion exactly; every required class is an ASCII-whitespace-delimited token (case-sensitive); every attribute criterion exists and, if a value is given, equals it exactly. Criterion names are looked up as `Tag::get` looks them up (FR-SOUP-024).
**Priority**: must
**Source**: `query/filter.rs` (`Filter::matches`)
**Verified by**: `filter.rs` tests `test_filter_matches_*`, `test_filter_not_matches_*`, `test_empty_filter_matches_all_elements`, `crates/scrape-core/tests/accept_447_dom.rs`

### FR-QRY-027: `Filter::is_empty`
WHEN a filter has no tag, classes, id or attributes, THE SYSTEM SHALL report `is_empty() == true`, and such a filter SHALL match every element (and no text or comment node).
**Priority**: should
**Source**: `query/filter.rs` (`is_empty`, `matches`)
**Verified by**: `filter.rs::test_filter_new`, `test_empty_filter_matches_all_elements`

### FR-QRY-028: Filter search
WHEN `find_by_filter` or `find_first_by_filter` is called, THE SYSTEM SHALL test the root and then every descendant in document order, returning all matches / the first match, and an empty result for an empty document.
**Priority**: must
**Source**: `query/filter.rs`
**Verified by**: `filter.rs::test_find_by_filter`, `test_find_first_by_filter`, `test_find_by_filter_empty_document`, `test_find_first_by_filter_no_match`

### FR-QRY-029: Selector explanation
WHEN `explain(selector)` is called, THE SYSTEM SHALL compile the selector and return a `SelectorExplanation { source, specificity, description, performance_notes, hints, estimated_matches: None }`; `explain_with_document` SHALL also set `estimated_matches` to the `find_all_compiled` count; both SHALL return `InvalidSelector` for invalid input (including the empty string).
**Priority**: must
**Source**: `query/explain.rs` (`explain`, `explain_with_document`, `SelectorExplanation::analyze*`)
**Verified by**: `explain.rs::test_explain_invalid_selector`; `tests/phase19_edge_cases.rs::test_empty_selector_error`, `test_explain_*`; docs example in `book/src/intermediate/compiled-selectors.md`

### FR-QRY-030: Specificity computation
WHEN a selector list is analyzed, THE SYSTEM SHALL report the highest specificity of its selectors as computed by the `selectors` crate (CSS rules: `:not()` counts as its argument, structural pseudo-classes as a class). Each count is clamped at 1023.
**Priority**: should
**Source**: `query/explain.rs` (`calculate_specificity`)
**Verified by**: `tests/accept_batch342_query.rs::test_explain_specificity_*`; `explain.rs::test_specificity_calculation`; `tests/phase19_edge_cases.rs::test_explain_multiple_classes`, `test_explain_id_selector`, `test_explain_type_selector`

### FR-QRY-031: `Specificity` value type
WHEN `Specificity` values are compared or rendered, THE SYSTEM SHALL order them lexicographically by (ids, classes, elements), expose `value()` as `ids<<32 | classes<<16 | elements`, and format as `(a, b, c)` through `display()`/`Display`; `Default` is `(0, 0, 0)`.
**Priority**: should
**Source**: `query/specificity.rs`
**Verified by**: `specificity.rs` tests (`test_specificity_*`)

### FR-QRY-032: Human-readable description
WHEN a selector list consists solely of one `#id` or one `.class`, THE SYSTEM SHALL describe it as "Element with ID '..'" / "Elements with class '..'"; otherwise by the first combinator present in priority child, descendant, adjacent sibling, general sibling; else "Elements matching '<source>'".
**Priority**: could
**Source**: `query/explain.rs` (`Structure::of`, `generate_description`)
**Verified by**: `explain.rs::test_description_generation`, `test_sibling_combinators_are_described`; `tests/acceptance_274.rs::test_explain_whitespace_in_attribute_value_is_not_a_descendant_selector`

### FR-QRY-033: Performance hints
WHEN a selector is analyzed, THE SYSTEM SHALL emit `AvoidUniversalSelector` if an explicit `*` is present, `TooBroad` plus a "Deep descendant chain" note if more than 3 compounds are in the longest complex selector, and `Optimal` only for selectors without `:has()`, `:is()`, `:where()` or `of S`, looking into nested lists. `OptimizationHint` has no `UseIdSelector` or `PreferChildCombinator` variants.
**Priority**: could
**Source**: `crates/scrape-core/src/query/explain.rs`
**Verified by**: `explain.rs::test_explain_performance_hint_universal`, `test_explain_id_selector_optimal`, `test_explain_class_selector_optimal`, `test_explain_deep_nesting`, `test_explain_cache_suggestion`, `test_sibling_chain_depth_drives_hints`, `test_escaped_id_is_not_reported_as_indexed`; `tests/acceptance_274.rs::test_explain_asterisk_in_attribute_value_is_not_universal`, `test_explain_compound_id_class_is_not_optimal`

### FR-QRY-034: Explanation formatting
WHEN `SelectorExplanation::format()` is called, THE SYSTEM SHALL render `Selector:`, `Specificity:`, `Description:`, optional `Estimated matches:`, then `Performance:` and `Optimization hints:` sections only if non-empty.
**Priority**: could
**Source**: `query/explain.rs` (`format`, `format_hint`)
**Verified by**: `explain.rs::test_format_output` (header lines only)

### FR-QRY-035: Text node iterator
WHEN `TextNodesIter::new(doc, root)` is iterated, THE SYSTEM SHALL yield the content of every text node in the subtree in depth-first document order, skipping comments, yielding the root itself if it is a text node, and yielding nothing for an unknown `NodeId`.
**Priority**: must
**Source**: `query/text.rs`
**Verified by**: `text.rs` tests `test_text_nodes_*`; `tests/acceptance_275.rs::test_tag_new_out_of_range_id_yields_nothing`

### FR-QRY-036: `QueryError` API
WHEN a `QueryError` is inspected, THE SYSTEM SHALL provide `invalid_selector(msg)`, `invalid_selector_at(msg, line, col)`, `span()`, `line()`, `column()`, `Display` of `invalid selector[ at line L, column C]: <message>`, and `Clone`, `PartialEq`, `Eq`; the enum is `#[non_exhaustive]`.
**Priority**: must
**Source**: `query/error.rs`
**Verified by**: `error.rs` tests `test_query_error_*`; `tests/issue_batch_317.rs::test_query_error_converts_into_error`

### FR-QRY-037: Result alias and "not found" distinction
WHEN a query completes without a match, THE SYSTEM SHALL return `Ok(None)`/`Ok(vec![])` rather than an error, so `QueryResult<Option<_>>` separates "not found" from "invalid selector".
**Priority**: must
**Source**: `query/error.rs` (`QueryResult`); `query/find.rs`
**Verified by**: `find.rs::test_find_returns_none_when_not_found`, `test_find_invalid_selector`

### FR-QRY-038: Public surface of `query`
WHEN the crate is consumed, THE SYSTEM SHALL re-export from `scrape_core::query`: `CompiledSelector`, `compile_selector`, `QueryError`, `QueryResult`, `OptimizationHint`, `SelectorExplanation`, `explain`, `explain_with_document`, `select_attr(_within)`, `select_text(_within)`, `Filter`, `find_by_filter`, `find_first_by_filter`, the eight `find*` functions, `Specificity`, `TextNodesIter`; `matches_selector` and `parse_selector` SHALL be `pub(crate)`.
**Priority**: must
**Source**: `query/mod.rs`
**Verified by**: doc-tests in `query/mod.rs`; compile-time use in `soup.rs`, `tag.rs`

### FR-QRY-039: Test one element against a selector
WHEN `Tag::matches(selector)` or `Tag::matches_compiled(selector)` is called, THE SYSTEM SHALL return `true` iff the element is in the document-wide result of the selector, except that `:scope` is the tag itself. `Tag::matches` SHALL return `Err` only for an invalid selector.
**Priority**: must
**Source**: `tag.rs` (`matches`, `matches_compiled`)
**Verified by**: `tests/accept_batch342_tag_api.rs`

### FR-QRY-040: Relational and list pseudo-classes
WHEN `:has()`, `:is()`, `:where()` or `:nth-child(.. of S)` is matched THE SYSTEM SHALL follow CSS semantics and specificity, and the indexed fast path SHALL NOT take an id or class from a nested list. Within one query, matching `:has()` and `of S` SHALL take time in proportion to the number of elements (FR-QRY-046); the costs that remain (a new evaluation for every per-element call, `:-scrape-contains()`) are documented in the `CompiledSelector` rustdoc and the book.
**Priority**: must
**Source**: `crates/scrape-core/src/query/selector.rs`, `query/compiled.rs`
**Verified by**: `crates/scrape-core/tests/accept_363.rs`

### FR-QRY-041: Form-state pseudo-classes
WHEN `:checked`, `:selected` (extension: `option[selected]`), `:disabled`, `:enabled`, `:required`, `:optional` or `:read-only` is matched THE SYSTEM SHALL derive the state from the markup alone, for HTML elements, honoring disabled `fieldset` (except its first `legend`) and `optgroup` and the nearest valid `contenteditable`.
**Priority**: must
**Source**: `crates/scrape-core/src/query/pseudo.rs`
**Verified by**: `crates/scrape-core/tests/accept_371.rs`, `query/pseudo.rs` tests

### FR-QRY-042: Language pseudo-class
WHEN `:lang(list)` is matched THE SYSTEM SHALL compare, by RFC 4647 extended filtering, the language of the nearest `lang` or `xml:lang` (HTML elements read `lang` first, SVG and MathML elements `xml:lang` first) for HTML elements, ignoring a `content-language` `meta`. Elements of an XML document never match.
**Priority**: must
**Source**: `crates/scrape-core/src/query/pseudo.rs`
**Verified by**: `query/pseudo.rs` tests, `crates/scrape-core/tests/accept_371.rs`

### FR-QRY-043: Text-containment pseudo-class
WHEN `:-scrape-contains("text")` is matched THE SYSTEM SHALL require exactly one quoted, non-empty string and match elements whose subtree text contains it case-sensitively. An empty string SHALL be refused with a reason saying that the argument must not be empty, and the span SHALL cover the argument.
**Priority**: must
**Source**: `crates/scrape-core/src/query/pseudo.rs`
**Verified by**: `crates/scrape-core/tests/accept_370.rs`, `crates/scrape-core/tests/accept_447_selectors.rs`

### FR-QRY-044: Tree dependence of a compiled selector
WHEN `CompiledSelector::depends_on_tree()` is called THE SYSTEM SHALL return `true` iff the selector has a combinator or a tree-structural pseudo-class (positional, `:root`, `:empty`, `:scope`, `:has`) at any nesting level.
**Priority**: must
**Source**: `crates/scrape-core/src/query/compiled.rs`
**Verified by**: `scrape-cli` `--stream` rejection tests

### FR-QRY-045: Selectors on XML documents
WHEN a selector runs on a document from `parse_xml` THE SYSTEM SHALL compare type names ignoring ASCII case (a prefix is written `media\:title`), match `:root` on the document element, and never match the link and form-state pseudo-classes or `:lang()`.
**Priority**: must
**Source**: `crates/scrape-core/src/query/{pseudo,find}.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_xml.rs`

### FR-QRY-046: Matching time of combinators, counting and relational pseudo-classes
WHEN a selector with combinators, also inside `:is()`, `:where()`, `:not()`, `:has()` or `:nth-child(.. of S)`, is matched against many elements within one query THE SYSTEM SHALL evaluate each compound selector at most once per element, keeping at most 64 bytes per node for these answers. For counting pseudo-classes (`:nth-*`, `*-of-type`, `of S`) it SHALL walk each group of siblings once for each way of counting, shared by all selectors of the list, so that the time stays linear in the number of elements. `:has()` SHALL be evaluated without recursion on tree depth or sibling count. Answers are not kept between calls: `Tag::find*`, `select*`, `matches` or `closest` called once per element start over each time, and `:-scrape-contains()` costs the number of nodes times the depth.
**Priority**: must
**Source**: `crates/scrape-core/src/query/{matcher,selector}.rs`
**Verified by**: `query/matcher.rs` tests (step counts, small stack, differential test against matching one element at a time); `crates/scrape-core/tests/accept_selector_scaling*.rs`

### FR-QRY-047: Combinator limit
WHEN a selector string has more than 256 combinators in total, counted over all selectors of the list and those nested in them (`:has()` included), THE SYSTEM SHALL fail with `QueryError::InvalidSelector`.
**Priority**: must
**Source**: `crates/scrape-core/src/query/selector.rs` (`parse_selector`)
**Verified by**: `query/matcher.rs` tests (on a 1 MiB stack)

## 4. Non-Functional Requirements

### NFR-PERF-QRY-001: Constant-time indexed lookups
WHEN a plain `#id` or `.class` selector is used, THE SYSTEM SHALL answer in time independent of document size (hash lookup), through the document index. **Verified by**: behavior tests only; no benchmark asserts it in `crates/scrape-core/benches/`.

### NFR-PERF-QRY-002: Selector parse cost avoided on reuse
`CompiledSelector` SHALL carry the parsed list so repeated matching does not re-parse. **Verified by**: `soup.rs::test_compiled_selector_reuse` (functional only).

### NFR-PERF-QRY-003: Explain latency
`explain` SHALL average below 1 ms per call for typical selectors. **Verified by**: `explain.rs::test_explain_under_1ms`, `tests/phase19_edge_cases.rs::test_explain_performance_is_fast` (wall-clock; potentially flaky on loaded CI).

### NFR-SEC-QRY-001: Sanitized selector errors
Selector error messages SHALL expose only a position and this crate's own wording, never parser internals. **Verified by**: `tests/accept_batch342_query.rs::test_invalid_selector_error_has_a_position`.

### NFR-SEC-QRY-002: No unsafe code
The module SHALL contain no `unsafe` (workspace lint `unsafe_code = "deny"`). **Verified by**: lint configuration in `Cargo.toml`.

### NFR-REL-QRY-001: Total over foreign or out-of-range node ids
Query helpers SHALL not panic for a `NodeId` absent from the document; they use `Document::get` and skip missing nodes. **Verified by**: `tests/acceptance_275.rs`.

### NFR-REL-QRY-002: Iterative traversal
`TextNodesIter` and `DescendantsIter` SHALL traverse with an explicit stack so deep trees do not overflow the call stack. **Verified by**: `tests/phase19_edge_cases.rs::test_very_deep_nesting`, `tests/navigation.rs::navigation_deeply_nested`.

### NFR-COM-QRY-001: Forward-compatible enums
`QueryError` and `OptimizationHint` SHALL be `#[non_exhaustive]`. **Verified by**: declarations in `query/error.rs`, `query/explain.rs`.

### NFR-USE-QRY-001: Documented public API
Every public item SHALL carry rustdoc (`missing_docs = "warn"`) with doc-test examples for non-trivial functions. **Verified by**: doc-tests in `compiled.rs`, `find.rs`, `extraction.rs`, `filter.rs`, `mod.rs`.

### NFR-MNT-QRY-001: Lint hygiene
The module SHALL compile warning-free under workspace pedantic and nursery clippy with `unwrap_used`/`expect_used` warned and lint suppression only via `#[expect(.., reason = ..)]` (`text.rs`, `selector.rs` use it). **Verified by**: CI `mise run lint:clippy`.

## 5. Data Model

| Type | Kind | Visibility | Notes |
|------|------|-----------|-------|
| `CompiledSelector { selector_list: SelectorList<ScrapeSelector>, source: String, lookup: Lookup<Box<str>> }` | struct | pub | `compile`, `source`; `selector_list()` is `pub(crate)` |
| `ScrapeSelector` | marker `SelectorImpl` | `pub` in private mod | `CssString` (ids, classes, attr values, namespace urls), `CssLocalName` (lowercased names) |
| `NonTSPseudoClass { Link, AnyLink }` | enum | `pub` in private mod | only extension pseudo-classes |
| `PseudoElement(!)` | uninhabited | `pub` in private mod | no pseudo-elements |
| `ElementWrapper<'a> { doc: &Document, id: NodeId }` | struct | `pub` in private mod | adapter implementing `selectors::Element`; equality is pointer + id |
| `QueryError::InvalidSelector { message: String, span: Option<SourceSpan> }` | enum | pub, non_exhaustive | |
| `Filter { tag: Option<String>, classes: Vec<String>, id: Option<String>, attrs: HashMap<String, Option<String>> }` | struct | pub | fields private |
| `SelectorExplanation { source, specificity, description, performance_notes, hints, estimated_matches }` | struct | pub fields | |
| `OptimizationHint { Optimal, TooBroad{..}, AvoidUniversalSelector, CacheSelector }` | enum | pub, non_exhaustive | |
| `Specificity { ids: u32, classes: u32, elements: u32 }` | struct | pub fields | `Copy`, `Ord`, `Default` |
| `TextNodesIter<'a> { doc, stack: Vec<NodeId> }` | struct | pub | `Iterator<Item = &'a str>` |

## 6. Edge Cases and Error Handling

| Case | Behavior | Evidence |
|------|----------|----------|
| Empty selector `""` | `InvalidSelector` | `phase19_edge_cases::test_empty_selector_error` |
| `[`, `div[[[`, `div > > span` | `InvalidSelector` | `phase19_edge_cases` |
| `#123`, `.123` | `InvalidSelector` (not fast-pathed) | `acceptance_274` |
| `#foo\@bar` | full matcher, unescaped match | `acceptance_274` |
| Duplicate ids | `find` returns first, `find_all` returns all | `acceptance_274` |
| `class=""` or no class | never matches `.x` | `find::test_fast_path_empty_class_attribute` |
| Class separated by NBSP / U+2003 / VT | one token, `.a` does not match | `acceptance_274` |
| Empty document | `find` None, `find_all` empty, filters empty | `find::test_find_empty_document`, `filter::test_find_by_filter_empty_document` |
| Content of `<template>` | not matched, not in text | `acceptance_274`, `issue_327_331` |
| `a[href` (unclosed attr) | parser-dependent, result unasserted | `phase19_edge_cases::test_unclosed_attribute_selector` |
| Nested `:has()`, `::before`, invalid argument of `:is()`/`:has()` | `InvalidSelector` | `accept_363.rs` |
| 257 or more combinators in total over the selector string | `InvalidSelector` spanning the whole selector | `query/matcher.rs` tests |
| Scope = text node or invalid id | descendants iterator yields nothing -> `None`/empty | derived |
| Uppercase `DIV` selector vs `<div>` | matches | derived (FR-QRY-007) |
| `Filter` class `"Item"` vs `class="item"` | no match (case-sensitive) | `filter.rs` logic |

## 7. Success Criteria

- SC-QRY-001: Every selector accepted by `parse_selector` returns identical results through `find_all`, `find_all_compiled` and (for plain `#id`/`.class`) the index path (`acceptance_274`).
- SC-QRY-002: Invalid selectors never panic and always surface `QueryError::InvalidSelector`.
- SC-QRY-003: `find`/`find_all` results are in document order with no duplicates.
- SC-QRY-004: Scoped queries never return the scope node or nodes outside the subtree.
- SC-QRY-005: `explain` never reports `Optimal` for a selector the fast path does not serve.
- SC-QRY-006: Cross-binding fixture suites (`tests/shared/test_cases.json`, `selectors` and `scoped_queries`) pass in Rust.

## 8. Agent Boundaries

**Always**
- Keep the fast path equivalent to the full matcher; add a parity assertion whenever the fast-path grammar changes.
- Keep class and ID matching case-sensitive and class tokenization ASCII-whitespace-only.
- Return `QueryError` for invalid selectors; never `unwrap` outside tests.

**Ask first**
- Enabling further `selectors` extensions or forgiving selector lists (changes the accepted grammar).
- Changing `:empty` whitespace semantics or `closest`/scope semantics.
- Adding variants to `QueryError` or `OptimizationHint` (both `non_exhaustive`, but bindings map them).

**Never**
- Add `unsafe`, `#[allow(..)]` or a `ring`-based dependency.
- Make a scoped search include the scope node without a breaking-change entry in `CHANGELOG.md`.
- Echo raw parser internals in selector error messages.

## 9. Open Questions

> [!question] `Filter` ignores case and index
> `Filter` attribute names and values are case-sensitive and lookups bypass the index, unlike CSS attribute names (FR-QRY-008). `Filter` is exported from the crate root but `find_by_filter` is only reachable as `scrape_core::query::find_by_filter`; `Soup`/`Tag` have no filter method. Severity: low.

> [!question] Timing-based tests
> `test_explain_under_1ms` and `test_explain_performance_is_fast`/`test_query_large_document_performance` assert wall-clock bounds and can flake on slow CI runners. Severity: low.

> [!question] Selector length and nesting unbounded
> No limit on selector length or on `:not(:not(...))` nesting is enforced by this module. Behavior depends on `selectors`/`cssparser` recursion limits. [NEEDS CLARIFICATION: is a limit required for untrusted selectors?] Severity: low.

## 10. See Also

- [[plan]], [[tasks]]
- [[../soup-api/spec]] (`Soup`, `Tag` wrappers, `Error::Query`)
- [[../product/SRS]]
- `book/src/intermediate/selectors.md`, `CHANGELOG.md` `[0.3.0]` (#274 follow-ups, #321, #333, #336)
