---
tags: [sdd, delta, streaming]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# streaming: url-encoding-streaming-handlers

Issues #453-#459 and #461-#464.

## ADDED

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

## MODIFIED

### FR-STRM-004: Preallocation clamp

**Old**: WHEN processing starts THE SYSTEM SHALL preallocate `min(buffer_size, 1 MiB, max_memory)` for the `lol_html` parsing buffer.

**New**: WHEN processing starts THE SYSTEM SHALL preallocate `min(buffer_size, 1 MiB, max_memory / 4)` for the `lol_html` parsing buffer.

### FR-STRM-009: End-tag handler

**Old**: WHEN the end tag of an element matching the selector is reached, THE SYSTEM SHALL invoke the end-tag handler with the tag name; void elements and elements closed implicitly, including by the end tag of an ancestor, SHALL never reach it. For a selector that needs verification (FR-STRM-034) the handler is attached only to verified elements. One handler instance is shared by all matched elements behind `Arc<Mutex<_>>`; a poisoned mutex is recovered.

**New**: WHEN the end tag of an element matching the selector is reached, THE SYSTEM SHALL invoke the end-tag handler with a `StreamingEndTag` view of that tag (FR-STRM-036), once per matching element; void elements and elements closed implicitly, including by the end tag of an ancestor, SHALL never reach it. For a selector that needs verification (FR-STRM-034) the handler is attached only to verified elements. One handler instance is shared by all matched elements behind `Arc<Mutex<_>>`; a poisoned mutex is recovered.

### FR-STRM-027: Memory limit

**Old**: WHEN the memory accounted by `lol_html` exceeds `StreamingConfig::max_memory` and the action is `Fail` THE SYSTEM SHALL return `Error::StreamingMemoryLimit` and every later call SHALL return `InvalidStreamingState`. Accounted are an unfinished tag or comment that a handler has to see whole (with `on_comment` or `on_doctype`, any comment or doctype), and every element without its own end tag so far (up to 128 bytes each, selected or not); document length alone does not count.

**New**: WHEN the memory accounted by `lol_html` exceeds `StreamingConfig::max_memory` and the action is `Fail` THE SYSTEM SHALL return `Error::StreamingMemoryLimit` and every later call SHALL return `InvalidStreamingState`. Accounted are the preallocated parsing buffer (FR-STRM-004), an unfinished tag or comment that a handler has to see whole (with `on_comment` or `on_doctype`, any comment or doctype), a tag's attribute list, and every element without its own end tag so far (up to 128 bytes each, selected or not); document length alone does not count. The text of a token that arrives whole in one `write` with nothing held over does not count; while something is held, the whole next chunk is buffered behind it and counts. A limit below about 4 KiB can be too small even for a short document, and the documentation SHALL say so.

### FR-STRM-031: Pass-through at the memory limit

**Old**: WHERE `StreamingConfig::on_memory_limit(MemoryLimitAction::PassThrough)` is set, WHEN the memory limit is reached THE SYSTEM SHALL write everything accepted and not yet emitted to the sink unchanged, copy later chunks to the sink, return `Ok` from `write` and `end`, run no handler again (`on_document_end` included) and report `passed_through` on `StreamingSoup<Processing>::passed_through()` and `StreamingStats::passed_through`. Without edits the output SHALL equal the input, except for text read by a text handler, which is decoded and encoded again. What is emitted of an element that a handler was removing or replacing at that moment is undefined. The default `MemoryLimitAction::Fail` behaves as FR-STRM-027. The documentation SHALL warn against using pass-through with handlers that remove unsafe content.

**New**: WHERE `StreamingConfig::on_memory_limit(MemoryLimitAction::PassThrough)` is set, WHEN the memory limit is reached THE SYSTEM SHALL write everything accepted and not yet emitted to the sink unchanged, copy later chunks to the sink, return `Ok` from `write` and `end`, run no handler again (`on_document_end` included) except the pass-through handlers (FR-STRM-035) and report `passed_through` on `StreamingSoup<Processing>::passed_through()` and `StreamingStats::passed_through`. Without edits the output SHALL equal the input, except for text read by a text handler, which is decoded and encoded again. What is emitted of an element that a handler was removing or replacing at that moment is undefined. The default `MemoryLimitAction::Fail` behaves as FR-STRM-027. The documentation SHALL warn against using pass-through with handlers that remove unsafe content.

### FR-STRM-034: Decoded attribute values in selectors

**Old**: WHEN a selector compares an attribute, class or id value THE SYSTEM SHALL compare the decoded value: it SHALL widen the `lol_html` selector with candidates, typed as the list member is, for values that hold `&` or a carriage return in the source, and verify each reached element with the query engine before any user handler edits it. Text handlers SHALL receive text while a verified matching element is open. Two limits are documented: a non-ASCII operand matches reliably only when the page is UTF-8 or the encoding comes from the label or a byte order mark; and a value selector without a type (`.row`, `[title=x]`) makes the attributes of every tag count against `max_memory`.

**New**: WHEN a selector compares an attribute, class or id value THE SYSTEM SHALL compare the decoded value: it SHALL widen the `lol_html` selector with candidates, typed as the list member is, for values that hold `&` or a carriage return in the source, and verify each reached element with the query engine before any user handler edits it. For an operand that holds U+FFFD, which the DOM also reads for a raw NUL, the candidate SHALL be the presence of the attribute and every reached element SHALL be verified (#456). A selector SHALL read only its own attributes while decoding changes none that it compares; otherwise the verifications of one stream SHALL share one decoded start tag, built once per tag from the attributes any verification looks at and freed when `write` returns (#455). Text handlers SHALL receive text while a verified matching element is open. Two limits are documented: a non-ASCII operand matches reliably only when the page is UTF-8 or the encoding comes from the label or a byte order mark; and a value selector without a type (`.row`, `[title=x]`) makes the attributes of every tag count against `max_memory`.

## REMOVED

- Out of Scope entry "`on_end_tag` in the language bindings": the bindings now expose it (#458).

## Deviations

- **Breaking**: `on_end_tag` handlers receive `&mut StreamingEndTag` instead of `&str` (#458).

- The shared start-tag cache of the plan is consulted only when decoding changes a compared value or an operand holds U+FFFD; consulting it always regressed distinct-attribute and attribute-heavy input.

- Preallocation below the limit means an oversized tag that arrives whole in one `write` no longer trips `max_memory`; tests feed it in two writes (FR-STRM-027).

- Fuzzing (#457): `streaming_fuzzer` byte 1 now selects the setup (memory limit, pass-through, encoding, selectors, handlers, editing). Without edits and text handlers a successful stream outputs its input, and the pass-through handler runs exactly once if `passed_through`, else never.

- Out of scope, filed: #465 (insertion at the end of an element with an omitted end tag is lost).
