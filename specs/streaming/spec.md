---
tags: [sdd, spec, streaming]
created: 2026-12-20
status: reverse-engineered
related: ["[[plan]]", "[[tasks]]", "[[../product/SRS]]", "[[../parallel/spec]]"]
---

# Streaming HTML Parser Specification

## 1. Overview

### Problem

Parsing a large HTML document into a DOM (`Soup`) requires memory proportional to the whole document. Callers that only need to observe or rewrite parts of a large or incrementally arriving document (link extraction, attribute rewriting, text harvesting) need a chunk-oriented, callback-driven API that never builds a tree.

### Goal

`StreamingSoup` (feature `streaming`) wraps `lol_html` 3.0 (`lol_html::send` API) behind a typestate lifecycle `Idle -> Processing -> Finished`. Callers register CSS-selector-scoped element, text, end-tag, document and pass-through handlers, feed bytes in arbitrary chunks, optionally receive the rewritten output through a sink, and read byte/element/text-node statistics at the end.

Implementation: `crates/scrape-core/src/streaming/` (`mod.rs`, `parser.rs`, `element.rs`, `config.rs`, `handlers.rs`). Re-exported at the crate root in `crates/scrape-core/src/lib.rs` (`ContentType`, `StreamingConfig`, `StreamingElement`, `StreamingSoup`, `StreamingStats`, `state`).

### Out of Scope

- Building or querying a DOM from a stream (use [[../dom/spec]] / `Soup`).
- Binding and CLI surfaces (specified in [[../bindings-python/spec]], [[../bindings-node/spec]], [[../bindings-wasm/spec]], [[../cli/spec]]).
- Constant (O(1)) memory. Memory is NOT constant; see [[#9. Open Questions]] and NFR-PERF-STRM-001.
- `<template>`-specific handlers, `Finished::output`, `HtmlRewriter`, `RewriterConfig` (removed in #321, CHANGELOG `[0.3.0]`).
- Async I/O: the API is synchronous and push-based.

## 2. User Stories

### US-STRM-001: Extract data from a large document without a DOM
**AS A** Rust developer scraping large pages
**I WANT** to register selector-scoped handlers and push chunks
**SO THAT** I can collect attributes and text without holding the whole tree.

- **GIVEN** a `StreamingSoup` with `on_element("a[href]", ..)`
- **WHEN** chunks `<a hr` and `ef='x'>L</a>` are written
- **THEN** the handler fires exactly once with `href == "x"`.

### US-STRM-002: Rewrite HTML on the fly
**AS A** developer sanitising or annotating HTML
**I WANT** to mutate attributes and content of matched elements and receive the output bytes
**SO THAT** I can forward rewritten HTML downstream incrementally.

- **GIVEN** `on_element("a", |el| el.set_attribute("rel", "noopener"))` and `start_with_output(sink)`
- **WHEN** `<a>L</a>` is written and the stream ended
- **THEN** the sink received `<a rel="noopener">L</a>`.

### US-STRM-003: Fail safely when a handler errors
**AS A** developer
**I WANT** a handler error to surface unchanged from `write`/`end`
**SO THAT** I can distinguish my own errors and the stream cannot be misused afterwards.

- **GIVEN** a handler returning `Err(Error::handler_error(..))`
- **WHEN** `write` triggers it
- **THEN** `write` returns that exact error and every later `write`/`end` returns `Error::InvalidStreamingState`.

### US-STRM-004: Observe progress
**AS A** developer
**I WANT** statistics (bytes, element handler calls, text nodes)
**SO THAT** I can verify what the parse saw.

- **GIVEN** a finished stream
- **WHEN** `stats()` is read
- **THEN** it returns `StreamingStats { bytes_processed, elements_count, text_nodes_count, passed_through }`.

## 3. Functional Requirements

### FR-STRM-001: Default construction
WHEN `StreamingSoup::new()` or `StreamingConfig::default()` is called, THE SYSTEM SHALL use `buffer_size = 8192`, `strict_mode = false` and `max_memory = 64 MiB`.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/config.rs`
**Verified by**: `config.rs::tests::test_streaming_config_default`, `parser.rs::tests::test_streaming_soup_new`

### FR-STRM-002: Configured construction
WHEN `StreamingSoup::with_config(config)` is called, THE SYSTEM SHALL store the configuration and start in the `Idle` state with no handlers.
**Priority**: must
**Source**: `streaming/parser.rs` (`with_config`, `IdleData`)
**Verified by**: `parser.rs::tests::test_streaming_soup_with_config`

### FR-STRM-003: Config builder
WHEN `StreamingConfig::buffer_size(n)`, `max_memory(n)`, `strict_mode(b)`, `encoding(label)` or `on_memory_limit(action)` is called, THE SYSTEM SHALL return the config with that field set; the struct SHALL be `#[non_exhaustive]` so external callers must use the builder.
**Priority**: must
**Source**: `streaming/config.rs`
**Verified by**: `config.rs::tests::test_streaming_config_builder`

### FR-STRM-004: Preallocation clamp
WHEN processing starts THE SYSTEM SHALL preallocate `min(buffer_size, 1 MiB, max_memory / 4)` for the `lol_html` parsing buffer.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/parser.rs`
**Verified by**: `parser.rs::tests::test_oversized_buffer_is_clamped` (checks no abort with `usize::MAX`), `crates/scrape-core/tests/accept_454_streaming.rs`, `accept_454_streaming_holdout.rs`

### FR-STRM-005: Strict mode passthrough
WHEN `strict_mode` is true, THE SYSTEM SHALL pass `with_strict(true)` to `lol_html` so that parsing ambiguities fail from `write`/`end` as `Error::Streaming`.
**Priority**: should
**Source**: `streaming/parser.rs:start_with_output`, `rewriting_error`
**Verified by**: none found (only the config flag is tested)

### FR-STRM-006: Element handler registration
WHEN `on_element(selector, handler)` is called in `Idle`, THE SYSTEM SHALL parse `selector` with `lol_html::Selector`, store the handler and return `&mut Self` for chaining.
**Priority**: must
**Source**: `streaming/parser.rs` (`register`, `on_element`)
**Verified by**: `tests/streaming.rs::test_streaming_element_handler`, `parser.rs::tests::test_register_multiple_handlers`

### FR-STRM-007: Invalid selector rejection
WHEN a selector the streaming parser does not accept is passed to `on_element`, `on_text` or `on_end_tag`, THE SYSTEM SHALL return `Error::Streaming` and register nothing. The selector is compiled by the query engine first: a selector it rejects is reported as `invalid streaming selector` with the query engine error as the cause; a selector only `lol_html` rejects carries the `lol_html` cause.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/failure.rs`
**Verified by**: `tests/acceptance_270.rs::test_on_handlers_reject_invalid_selectors_without_panicking`, `tests/streaming.rs::test_streaming_empty_selector`, `crates/scrape-core/tests/accept_447_selectors.rs`

### FR-STRM-008: Text handler
WHEN text inside an element matching the selector is parsed, THE SYSTEM SHALL invoke the text handler once per non-empty `lol_html` text chunk with the chunk as it appears in the source (character references such as `&amp;` are NOT decoded); one text node may be delivered in several calls.
**Priority**: must
**Source**: `streaming/parser.rs:text_handler`
**Verified by**: `tests/acceptance_270.rs::test_on_text_receives_matching_text_across_chunks`

### FR-STRM-009: End-tag handler
WHEN the end tag of an element matching the selector is reached, THE SYSTEM SHALL invoke the end-tag handler with a `StreamingEndTag` view of that tag (FR-STRM-036), once per matching element; void elements and elements closed implicitly, including by the end tag of an ancestor, SHALL never reach it. For a selector that needs verification (FR-STRM-034) the handler is attached only to verified elements. One handler instance is shared by all matched elements behind `Arc<Mutex<_>>`; a poisoned mutex is recovered.
**Priority**: must
**Source**: `streaming/parser.rs:end_tag_handler`
**Verified by**: `tests/acceptance_270.rs::test_on_end_tag_fires_for_matching_elements_only`, `tests/accept_458_streaming.rs`, `tests/accept_458_streaming_holdout.rs`

### FR-STRM-010: Chunk-boundary independence
WHEN a tag, attribute, text node or end tag is split across `write` calls at any byte offset, THE SYSTEM SHALL behave as if the input had been written in one piece (each element handler fires once).
**Priority**: must
**Source**: `streaming/parser.rs:write` (delegates to persistent `lol_html` rewriter)
**Verified by**: `tests/acceptance_270.rs::test_on_element_tag_split_across_chunks_fires_once`, `tests/streaming.rs::test_streaming_multi_chunk`, doc-tests in `parser.rs`/`mod.rs`

### FR-STRM-011: Output sink
WHEN `start_with_output(sink)` is used, THE SYSTEM SHALL call `sink` with rewritten bytes as `lol_html` produces them, and with the unchanged input after pass-through (FR-STRM-031); WHEN `start()` is used the output SHALL be discarded (`|_| {}`).
**Priority**: must
**Source**: `streaming/parser.rs:start`, `start_with_output`
**Verified by**: `tests/acceptance_270.rs::test_start_with_output_streams_rewritten_bytes`, `tests/streaming.rs::test_streaming_element_modification`

### FR-STRM-012: Handler error propagation
WHEN a handler returns `Err(e)`, THE SYSTEM SHALL return that same `Error` from `write`/`end`; rewriting failures SHALL map to `Error::Streaming` and the memory limit to `Error::StreamingMemoryLimit`.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/`
**Verified by**: `tests/acceptance_270.rs::test_write_handler_error_is_returned_unchanged_and_poisons_the_stream`, `tests/streaming.rs::test_streaming_handler_error_propagation`

### FR-STRM-013: Failed stream is poisoned
WHEN `write` or `end` fails, THE SYSTEM SHALL drop the `lol_html` rewriter (it panics if reused after a fatal error) and every subsequent `write`/`end` SHALL return `Error::InvalidStreamingState`.
**Priority**: must
**Source**: `streaming/parser.rs` (`stage.take()` in `write` and `end`)
**Verified by**: `tests/acceptance_270.rs::test_write_handler_error_is_returned_unchanged_and_poisons_the_stream`

### FR-STRM-014: End transition
WHEN `end()` is called on `Processing`, THE SYSTEM SHALL flush the rewriter, consume the processor and return `StreamingSoup<Finished>` holding `StreamingStats`.
**Priority**: must
**Source**: `streaming/parser.rs:end`
**Verified by**: `parser.rs::tests::test_state_transitions`, `tests/streaming.rs::test_streaming_stats_accumulation`

### FR-STRM-015: Batched writes
WHEN `write_all(chunks)` is called, THE SYSTEM SHALL write each chunk in order and stop at the first error.
**Priority**: should
**Source**: `streaming/parser.rs:write_all`
**Verified by**: `parser.rs::tests::test_write_all` (success path only)

### FR-STRM-016: Byte statistics
THE SYSTEM SHALL report `bytes_processed` as the sum of lengths of all chunks passed to `write`, including a chunk whose write failed (the counter is incremented before the rewriter is invoked).
**Priority**: must
**Source**: `streaming/parser.rs:write`
**Verified by**: `tests/streaming.rs::test_streaming_no_handlers`, `test_streaming_stats_accumulation`, `tests/acceptance_270.rs` (bytes_processed == 20); failed-chunk accounting: none found

### FR-STRM-017: Element statistics
THE SYSTEM SHALL report `elements_count` as the number of element-handler invocations (each registered `on_element` handler counts separately, so an element matched by two handlers counts twice; `on_end_tag` handlers do not count).
**Priority**: must
**Source**: `streaming/parser.rs:element_handler`
**Verified by**: `tests/streaming.rs::test_streaming_selector_specificity`; multi-handler double count: none found

### FR-STRM-018: Text-node statistics
THE SYSTEM SHALL report `text_nodes_count` as the number of times a text handler observed `chunk.last_in_text_node()` for text it was allowed to receive, i.e. one per complete text node per registered text handler.
**Priority**: should
**Source**: `streaming/parser.rs:text_handler`
**Verified by**: `tests/acceptance_270.rs::test_on_text_receives_matching_text_across_chunks`

### FR-STRM-019: Element read API
WHEN a handler receives `&mut StreamingElement`, THE SYSTEM SHALL expose `tag_name()`, `has_attribute(name)`, `get_attribute(name) -> Option<String>` and `attributes() -> impl Iterator<Item=(String,String)>`, with attribute values decoded as the DOM parser decodes them.
**Priority**: must
**Source**: `streaming/element.rs`
**Verified by**: `tests/streaming.rs::test_streaming_element_handler`, `test_streaming_attribute_operations`, `test_streaming_selector_specificity`; `attributes()`: none found

### FR-STRM-020: Attribute mutation
WHEN `set_attribute(name, value)` is called, THE SYSTEM SHALL take `value` as plain text and escape it, so that reading it back returns `value`. WHEN `set_attribute(name, value)` fails inside `lol_html` (invalid name), THE SYSTEM SHALL return `Error::HandlerError("failed to set attribute: ...")`; `remove_attribute` SHALL be a no-op for absent attributes.
**Priority**: must
**Source**: `streaming/element.rs:set_attribute`, `remove_attribute`
**Verified by**: `tests/streaming.rs::test_streaming_attribute_operations`; invalid-name error path: none found

### FR-STRM-021: Content mutation with escaping
WHEN `before`, `after`, `prepend`, `append`, `set_inner_content` or `replace` is called, THE SYSTEM SHALL apply it at the corresponding position, escaping the content for `ContentType::Text` (`<i>` becomes `&lt;i&gt;`) and inserting it raw for `ContentType::Html`.
**Priority**: must
**Source**: `streaming/element.rs` (`ContentType`, `From<ContentType>`)
**Verified by**: `tests/streaming.rs::test_streaming_content_insertion_methods`

### FR-STRM-022: Removal
WHEN `remove()` is called, THE SYSTEM SHALL drop the element and its content; WHEN `remove_and_keep_content()` is called, THE SYSTEM SHALL drop only the start/end tags. An element that can have content and has no end tag of its own is an error (FR-STRM-037).
**Priority**: should
**Source**: `streaming/element.rs:remove`, `remove_and_keep_content`
**Verified by**: none found

### FR-STRM-023: Typestate lifecycle
THE SYSTEM SHALL permit handler registration only on `StreamingSoup<Idle>`, `write`/`write_all`/`end` only on `Processing`, and `stats` only on `Finished`; the state set is sealed (`private::Sealed`) so external crates cannot add states.
**Priority**: must
**Source**: `streaming/parser.rs` (`state`, `StreamingState`, `private::Sealed`)
**Verified by**: compile-time only; no `compile_fail` test found

### FR-STRM-024: Thread transfer
THE SYSTEM SHALL keep `StreamingSoup<Processing>` `Send`: handlers require `Send + 'static` and use `lol_html::send` types.
**Priority**: should
**Source**: `streaming/handlers.rs` (`ElementFn`, `TextFn`, `EndTagFn`), `parser.rs` (`Settings::new_send`)
**Verified by**: `tests/acceptance_270.rs::test_streaming_soup_processing_is_send`

### FR-STRM-025: Charset adjustment
WHEN neither a byte order mark nor a known encoding label is given THE SYSTEM SHALL let a `<meta charset>` switch decoding for handlers (`adjust_charset_on_meta_tag`).
**Priority**: could
**Source**: `streaming/parser.rs:start_with_output`
**Verified by**: `crates/scrape-core/tests/accept_447_stream_api.rs`

### FR-STRM-026: Feature gating and error variants
WHERE the `streaming` feature is disabled, THE SYSTEM SHALL not compile the module nor the `InvalidStreamingState`, `HandlerError`, `Streaming`, `StreamingMemoryLimit` and `MissingEndTag` variants of `Error`. The feature enables `lol_html` and `encoding_rs`.
**Priority**: must
**Source**: `crates/scrape-core/src/error.rs`
**Verified by**: CI feature matrix (default vs all-features); no dedicated test

### FR-STRM-027: Memory limit
WHEN the memory accounted by `lol_html` exceeds `StreamingConfig::max_memory` and the action is `Fail` THE SYSTEM SHALL return `Error::StreamingMemoryLimit` and every later call SHALL return `InvalidStreamingState`. Accounted are the preallocated parsing buffer (FR-STRM-004), an unfinished tag or comment that a handler has to see whole (with `on_comment` or `on_doctype`, any comment or doctype), a tag's attribute list, and every element without its own end tag so far (up to 128 bytes each, selected or not); document length alone does not count. The text of a token that arrives whole in one `write` with nothing held over does not count; while something is held, the whole next chunk is buffered behind it and counts. A limit below about 4 KiB can be too small even for a short document, and the documentation SHALL say so.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/config.rs`
**Verified by**: `crates/scrape-core/tests/accept_359.rs`, `accept_454_streaming.rs`

### FR-STRM-028: Detached element
WHEN `StreamingElement::detach` is called THE SYSTEM SHALL return an owned `DetachedElement` with the same read and edit methods, and WHEN `StreamingElement::apply` receives it back THE SYSTEM SHALL apply its edits in call order, reads having reflected earlier edits.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/detached.rs`
**Verified by**: `crates/scrape-core/tests/accept_372.rs`

### FR-STRM-029: Stream slot
THE SYSTEM SHALL provide `streaming::StreamSlot`, the runtime form of the lifecycle for owners that hold a stream behind a shared reference, with the states idle, running, busy, ended and failed. `register` SHALL run only when idle. `take(start)` SHALL hand out the processor from idle or running and leave the slot busy. `restore`, `finish` and `fail` SHALL set the state and return the replaced one, so that the owner can drop it after releasing its lock. A refused call SHALL return `SlotRefusal::{Started, Busy, Ended, Failed}` with the messages `handlers must be registered before the first write`, `the stream cannot be used while it processes a chunk`, `the stream has ended` and `the stream failed on an earlier call`. A panic in `start` SHALL leave the slot failed. All three bindings SHALL use this type.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/slot.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_slot.rs`

### FR-STRM-030: Input encoding
WHEN `StreamingConfig::encoding(label)` is set THE SYSTEM SHALL choose the encoding in the order byte order mark, label, `meta` declaration, UTF-8; a byte order mark or a known label SHALL turn the `meta` adjustment off, and an unknown label SHALL be ignored. The rewriter SHALL be built by the first `write` or `end` that decides the byte order mark, holding the bytes of a mark split over chunks, which are part of the output. WHEN the declared encoding is not ASCII-compatible (UTF-16, ISO-2022-JP, replacement) THE SYSTEM SHALL return `Error::Streaming` from that call and fail the stream.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/{config,parser}.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_stream_api.rs`

### FR-STRM-031: Pass-through at the memory limit
WHERE `StreamingConfig::on_memory_limit(MemoryLimitAction::PassThrough)` is set, WHEN the memory limit is reached THE SYSTEM SHALL write everything accepted and not yet emitted to the sink unchanged, copy later chunks to the sink, return `Ok` from `write` and `end`, run no handler again (`on_document_end` included) except the pass-through handlers (FR-STRM-035) and report `passed_through` on `StreamingSoup<Processing>::passed_through()` and `StreamingStats::passed_through`. Without edits the output SHALL equal the input, except for text read by a text handler, which is decoded and encoded again. What is emitted of an element that a handler was removing or replacing at that moment is undefined. The default `MemoryLimitAction::Fail` behaves as FR-STRM-027. The documentation SHALL warn against using pass-through with handlers that remove unsafe content.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/{config,parser}.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_stream_api.rs`

### FR-STRM-032: Document handlers
WHEN `on_doctype`, `on_comment` or `on_document_end` is registered in `Idle` THE SYSTEM SHALL call the handler with an owned view (`StreamingDoctype`: `name`, `public_id`, `system_id`, read only; `StreamingComment`: `text`, `remove`, `replace`, the last edit wins; `StreamingDocumentEnd`: `append`) and apply the edits after it returns. `on_comment` sees every comment of the document; `on_document_end` runs once, inside `end`. Handler errors behave as FR-STRM-012/013, and `elements_count` does not count these handlers.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/document.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_stream_api.rs`

### FR-STRM-033: Selectors that depend on the tree
WHEN a selector passed to `on_element`, `on_text` or `on_end_tag` depends on other elements (a combinator or a positional pseudo-class, in any member of the list) THE SYSTEM SHALL return `Error::Streaming` and register nothing.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/selector.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_selectors.rs`

### FR-STRM-034: Decoded attribute values in selectors
WHEN a selector compares an attribute, class or id value THE SYSTEM SHALL compare the decoded value: it SHALL widen the `lol_html` selector with candidates, typed as the list member is, for values that hold `&` or a carriage return in the source, and verify each reached element with the query engine before any user handler edits it. For an operand that holds U+FFFD, which the DOM also reads for a raw NUL, the candidate SHALL be the presence of the attribute and every reached element SHALL be verified (#456). A selector SHALL read only its own attributes while decoding changes none that it compares; otherwise the verifications of one stream SHALL share one decoded start tag, built once per tag from the attributes any verification looks at and freed when `write` returns (#455). Text handlers SHALL receive text while a verified matching element is open. Two limits are documented: a non-ASCII operand matches reliably only when the page is UTF-8 or the encoding comes from the label or a byte order mark; and a value selector without a type (`.row`, `[title=x]`) makes the attributes of every tag count against `max_memory`.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/{selector,attribute_value}.rs`, `query/compiled.rs` (`Comparison`)
**Verified by**: `crates/scrape-core/tests/accept_447_selectors.rs`, `accept_454_streaming.rs`, `accept_455_streaming.rs`

### FR-STRM-035: Pass-through handler
WHEN `on_pass_through(handler)` is registered in `Idle` and the stream switches to pass-through THE SYSTEM SHALL run the handler once, inside the `write` or `end` that reaches the memory limit, with a `StreamingPassThrough` view; several handlers run in registration order and no other handler runs after them. With `MemoryLimitAction::Fail` it SHALL never run. `append(content, type)` SHALL write after all rewritten output and before the first unchanged byte, in call order, escaping `ContentType::Text`. IF a handler returns an error THEN that call SHALL return it unchanged, nothing is appended and the stream is failed, the held input having reached the sink. The switch can fall inside a comment, a tag or raw text, where how a parser reads the appended content is undefined; the documentation SHALL say so, advise using the handler only as a signal, and warn against appending untrusted data.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/{parser,document}.rs`
**Verified by**: `crates/scrape-core/tests/accept_459_streaming.rs`, `accept_459_streaming_holdout.rs`

### FR-STRM-036: End tag view
WHEN an end-tag handler runs THE SYSTEM SHALL pass it a `StreamingEndTag` whose `tag_name()` is lowercase, whose `before(content, type)` inserts between the element content and the end tag in call order, and whose `after(content, type)` inserts behind the end tag, a later call landing closer to the tag; `Text` is escaped, `Html` is raw, and edits apply after the handler returns. The output is undefined if another handler removes or replaces the element. The view offers no `remove` or `replace`.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/element.rs`
**Verified by**: `crates/scrape-core/tests/accept_458_streaming.rs`

### FR-STRM-037: Edits that need an end tag
THE SYSTEM SHALL NOT infer optional end tags. WHEN `append`, `after`, `set_inner_content`, `replace`, `remove` or `remove_and_keep_content` is made on an element that can have content, and an end tag of another name closes it, THE SYSTEM SHALL fail that `write` with `Error::MissingEndTag { tag_name }`; IF the input ends inside the element THEN `end` SHALL return the same error. The stream is unusable afterwards and the output already passed to the sink is incomplete. `before`, `prepend`, attribute edits, void elements and self-closing foreign elements are allowed. Two limits SHALL be documented and hold: only the names of tags are compared, so an element that HTML closed before its literal end tag is not detected (`p: remove()` on `<p>x<div>keep</div></p>z` gives `z` without an error); nothing is checked after a switch to pass-through, where `passed_through` is the only signal. Python raises `RuntimeError`; Node.js and WASM throw `Error`; the message names the tag.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/{element,parser}.rs`, `error.rs`
**Verified by**: `crates/scrape-core/tests/streaming.rs`, `accept_470_streaming*.rs`; one test per binding

## 4. Non-Functional Requirements

### NFR-PERF-STRM-001: Memory is bounded by nesting depth and unterminated tokens, not constant
Memory SHALL grow with the number of unclosed elements and with the length of an unterminated token (tag/comment split across chunks, buffered whole). Neither is limited. (`streaming/mod.rs` module docs; `book/src/basics/parsing.md:114-125`.) Verification: no test; `benches/streaming_memory.rs` measures throughput, not memory.

### NFR-PERF-STRM-002: Throughput benchmarks
`benches/streaming.rs` (init, registration, transitions, writes, memory overhead of the typestate) and `benches/streaming_memory.rs` (streaming vs single-shot parse at multiple sizes, chunked, text extraction) SHALL exist; both are no-ops (`dummy_bench`) when the feature is off.

### NFR-PERF-STRM-003: Cost of decoded-value verification
Against the implementation without verification, `p.item`, `p#main`, `div.c7`, `a[href^="/"]` and `.row` SHALL be at most 25% slower, and selectors that compare no value at most 5% slower. For match-heavy input (every record matches) the accepted ceiling is 1.3x for `on_element` and 1.55x for `on_text`. Bench group: `streaming_value_selectors` in `benches/streaming.rs`.

### NFR-SEC-STRM-001: Untrusted input needs a caller-side cap
No input size, nesting or token-length limit is enforced by the wrapper; callers SHALL cap input for untrusted HTML (module docs).

### NFR-REL-STRM-001: No panic from lol_html reuse
Failure SHALL never leave a usable rewriter behind (FR-STRM-013).

### NFR-MNT-STRM-001: Upstream isolation
`StreamingElement` SHALL wrap `lol_html::send::Element` so upstream API changes do not leak (`element.rs` docs).

### NFR-USE-STRM-001: Documentation
Public items carry doc comments; `on_*`/`start_with_output` have runnable doc-tests; `StreamingConfig` and `StreamingElement` examples use `ignore`.

### NFR-COM-STRM-001: Surfaces
Streaming is available from Rust, the Python, Node.js and WASM bindings, and the CLI (`--stream`).

### NFR-POR-STRM-001: Platform
`lol_html` is pure Rust; no platform-specific code in `streaming/`. WASM bindings enable the feature.

## 5. Data Model

| Type | Kind | Notes |
|------|------|-------|
| `StreamingSoup<S: StreamingState>` | struct, data = `S::Data` | `Idle`->`IdleData{config, handlers}`, `Processing`->`ProcessingData{stage, counters}`, `Finished`->`StreamingStats` |
| `state::{Idle, Processing, Finished}` | unit structs | sealed via `private::Sealed` |
| `StreamingConfig` | `#[non_exhaustive]` struct | `buffer_size = 8192`, `strict_mode = false`, `max_memory = 64 MiB`, `encoding: Option<String>`, `on_memory_limit: MemoryLimitAction` |
| `StreamSlot`, `SlotRefusal` | struct over a private enum; error enum | FR-STRM-029 |
| `StreamingDoctype`, `StreamingComment`, `StreamingDocumentEnd` | owned views | FR-STRM-032 |
| `StreamingEndTag`, `StreamingPassThrough` | owned views, re-exported under `streaming` | FR-STRM-036, FR-STRM-035 |
| `StartTags` | private cache shared by the verifications of a stream | FR-STRM-034 |
| `StreamingStats` | struct (`Default`, `Clone`, `Debug`) | `bytes_processed`, `elements_count`, `text_nodes_count` (all `usize`), `passed_through: bool` |
| `StreamingElement<'r,'s,'e>` | wrapper | holds `&'e mut lol_html::send::Element` |
| `ContentType` | enum `{Text, Html}` | `Copy`, converts to `lol_html::html_content::ContentType` |
| `Handler` (`pub`, in `pub(crate)` module) | enum `{Element, Text, EndTag}`; the end-tag closure takes `&mut StreamingEndTag` | boxed `FnMut + Send` closures; `Registration = (Selector, Handler)` |
| `Stage` | private enum `{Unbuilt, Rewriting, PassingThrough}` | `None` after a failed call |

## 6. Edge Cases and Error Handling

| Case | Behavior | Evidence |
|------|----------|----------|
| Empty, invalid or tree-dependent selector | `Error::Streaming`, no panic | `acceptance_270.rs`, `accept_447_selectors.rs` |
| UTF-16 byte order mark or label | `Error::Streaming`, stream failed | `accept_447_stream_api.rs` |
| Handler returns own `Error` | Returned unchanged from `write`/`end` | `acceptance_270.rs` |
| Any write/end after failure | `InvalidStreamingState("the stream failed on an earlier chunk")` | `acceptance_270.rs` |
| `buffer_size = usize::MAX` | Clamped to 1 MiB preallocation | `parser.rs` test |
| Tag split across chunks | Fires once | `acceptance_270.rs` |
| Edit needing an end tag on an element without its own | `MissingEndTag` from `write` or `end`, stream failed (FR-STRM-037) | `accept_470_streaming.rs` |
| Void element end-tag handler | Never invoked | doc comment; no test |
| Character references in text | Delivered undecoded | doc comment; no test |
| Empty text chunk | Skipped (no handler call) but `last_in_text_node` still counted | `parser.rs:text_handler`; no test |
| Two element handlers match one element | Both run, `elements_count` +2 | code; no test |
| Strict mode with ambiguous HTML | `HandlerError("rewriting failed: ...")` | code; no test |
| Zero chunks written, `end()` | Succeeds, all stats 0 | code; no test |
| `set_attribute` invalid name | `HandlerError` | code; no test |

## 7. Success Criteria

- SC-STRM-001: A tag split at any offset across chunks fires its handler exactly once.
- SC-STRM-002: Rewritten output through `start_with_output` equals the expected markup for all six insertion methods in both content types.
- SC-STRM-003: After any error, `write` and `end` return `InvalidStreamingState` and never panic.
- SC-STRM-004: `cargo nextest run -p scrape-core --features streaming` passes `tests/streaming.rs`, `tests/acceptance_270.rs` and in-file unit tests.

## 8. Agent Boundaries

**Always**: keep `StreamingSoup` typestate sealed; return handler errors unchanged; drop the rewriter on failure; keep doc-tests for public methods; update `CHANGELOG.md` for behavior changes.
**Ask first**: bumping `lol_html` major version; adding handler kinds (comments, doctype, document end); changing the streaming surface of the bindings or the CLI; changing `StreamingStats` semantics.
**Never**: reuse a `lol_html` rewriter after an error; claim constant memory; add `unsafe`; expose `lol_html` types in the public API; edit source while only reverse-engineering specs.

## 9. Open Questions

> [!question] Strict mode untested
> `StreamingConfig::strict_mode` is passed to `lol_html` but no test shows what fails. [NEEDS CLARIFICATION: which inputs are rejected by `lol_html` strict mode and with which `RewritingError` variant?]

> [!question] `elements_count` semantics
> Counts handler invocations, not unique elements; field doc says "Number of element handler calls" (consistent), but docs/README may read it as element count. Severity: low.

> [!question] `bytes_processed` includes failed chunk
> The counter is incremented before the write result is known (`parser.rs:write`); the failed stream's stats are unreachable (end errors), so impact is nil today.

> [!question] Ignored doc examples
> `StreamingConfig` and `StreamingElement` method examples are ```` ```ignore ````; they are not compiled. Violates the "runnable doc-tests" project rule.

## 10. See Also

[[plan]] · [[tasks]] · [[../query/spec]] · [[../parallel/spec]] · `book/src/advanced/streaming.md` · `tests/streaming.rs` · `tests/acceptance_270.rs`
