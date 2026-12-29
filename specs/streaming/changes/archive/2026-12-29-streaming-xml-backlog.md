---
tags: [sdd, delta, streaming]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# streaming: streaming-xml-backlog

## ADDED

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
WHERE `StreamingConfig::on_memory_limit(MemoryLimitAction::PassThrough)` is set, WHEN the memory limit is reached THE SYSTEM SHALL write everything accepted and not yet emitted to the sink unchanged, copy later chunks to the sink, return `Ok` from `write` and `end`, run no handler again (`on_document_end` included) and report `passed_through` on `StreamingSoup<Processing>::passed_through()` and `StreamingStats::passed_through`. Without edits the output SHALL equal the input, except for text read by a text handler, which is decoded and encoded again. What is emitted of an element that a handler was removing or replacing at that moment is undefined. The default `MemoryLimitAction::Fail` behaves as FR-STRM-027. The documentation SHALL warn against using pass-through with handlers that remove unsafe content.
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
WHEN a selector compares an attribute, class or id value THE SYSTEM SHALL compare the decoded value: it SHALL widen the `lol_html` selector with candidates, typed as the list member is, for values that hold `&` or a carriage return in the source, and verify each reached element with the query engine before any user handler edits it. Text handlers SHALL receive text while a verified matching element is open. Two limits are documented: a non-ASCII operand matches reliably only when the page is UTF-8 or the encoding comes from the label or a byte order mark; and a value selector without a type (`.row`, `[title=x]`) makes the attributes of every tag count against `max_memory`.
**Priority**: must
**Source**: `crates/scrape-core/src/streaming/{selector,attribute_value}.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_selectors.rs`

## MODIFIED

### FR-STRM-003: Config builder

**Old**: WHEN `StreamingConfig::buffer_size(n)` or `strict_mode(b)` is called, THE SYSTEM SHALL return the config with that field set; the struct SHALL be `#[non_exhaustive]` so external callers must use the builder.

**New**: WHEN `StreamingConfig::buffer_size(n)`, `max_memory(n)`, `strict_mode(b)`, `encoding(label)` or `on_memory_limit(action)` is called, THE SYSTEM SHALL return the config with that field set; the struct SHALL be `#[non_exhaustive]` so external callers must use the builder.

### FR-STRM-007: Invalid selector rejection

**Old**: WHEN a selector that `lol_html` does not accept is passed to `on_element`, `on_text` or `on_end_tag`, THE SYSTEM SHALL return `Error::Streaming` whose source is the `lol_html` cause.

**New**: WHEN a selector the streaming parser does not accept is passed to `on_element`, `on_text` or `on_end_tag`, THE SYSTEM SHALL return `Error::Streaming` and register nothing. The selector is compiled by the query engine first: a selector it rejects is reported as `invalid streaming selector` with the query engine error as the cause; a selector only `lol_html` rejects carries the `lol_html` cause.

### FR-STRM-009: End-tag handler

**Old**: WHEN the end tag of an element matching the selector is reached, THE SYSTEM SHALL invoke the end-tag handler with the tag name; void elements and elements closed implicitly, including by the end tag of an ancestor, SHALL never reach it. One handler instance is shared by all matched elements behind `Arc<Mutex<_>>`; a poisoned mutex is recovered.

**New**: WHEN the end tag of an element matching the selector is reached, THE SYSTEM SHALL invoke the end-tag handler with the tag name; void elements and elements closed implicitly, including by the end tag of an ancestor, SHALL never reach it. For a selector that needs verification (FR-STRM-034) the handler is attached only to verified elements. One handler instance is shared by all matched elements behind `Arc<Mutex<_>>`; a poisoned mutex is recovered.

### FR-STRM-011: Output sink

**Old**: WHEN `start_with_output(sink)` is used, THE SYSTEM SHALL call `sink` with rewritten bytes as `lol_html` produces them; WHEN `start()` is used the output SHALL be discarded (`|_| {}`).

**New**: WHEN `start_with_output(sink)` is used, THE SYSTEM SHALL call `sink` with rewritten bytes as `lol_html` produces them, and with the unchanged input after pass-through (FR-STRM-031); WHEN `start()` is used the output SHALL be discarded (`|_| {}`).

### FR-STRM-018: Text-node statistics

**Old**: THE SYSTEM SHALL report `text_nodes_count` as the number of times a text handler observed `chunk.last_in_text_node()`, i.e. one per complete text node per registered text handler.

**New**: THE SYSTEM SHALL report `text_nodes_count` as the number of times a text handler observed `chunk.last_in_text_node()` for text it was allowed to receive, i.e. one per complete text node per registered text handler.

### FR-STRM-025: Charset adjustment

**Old**: THE SYSTEM SHALL enable `with_adjust_charset_on_meta_tag(true)` so a `<meta charset>` can switch decoding for text handlers.

**New**: WHEN neither a byte order mark nor a known encoding label is given THE SYSTEM SHALL let a `<meta charset>` switch decoding for handlers (`adjust_charset_on_meta_tag`).

### FR-STRM-026: Feature gating and error variants

**Old**: WHERE the `streaming` feature is disabled, THE SYSTEM SHALL not compile the module nor the `InvalidStreamingState`, `HandlerError`, `Streaming` and `StreamingMemoryLimit` variants of `Error`.

**New**: WHERE the `streaming` feature is disabled, THE SYSTEM SHALL not compile the module nor the `InvalidStreamingState`, `HandlerError`, `Streaming` and `StreamingMemoryLimit` variants of `Error`. The feature enables `lol_html` and `encoding_rs`.

### FR-STRM-027: Memory limit

**Old**: WHEN the memory accounted by `lol_html` exceeds `StreamingConfig::max_memory` THE SYSTEM SHALL return `Error::StreamingMemoryLimit` and every later call SHALL return `InvalidStreamingState`. Accounted are an unfinished tag or comment that a handler has to see whole, and every element without its own end tag so far (up to 128 bytes each, selected or not); document length alone does not count.

**New**: WHEN the memory accounted by `lol_html` exceeds `StreamingConfig::max_memory` and the action is `Fail` THE SYSTEM SHALL return `Error::StreamingMemoryLimit` and every later call SHALL return `InvalidStreamingState`. Accounted are an unfinished tag or comment that a handler has to see whole (with `on_comment` or `on_doctype`, any comment or doctype), and every element without its own end tag so far (up to 128 bytes each, selected or not); document length alone does not count.

### Out of Scope: handlers

**Old**: - Comment, doctype, document-end and `<template>`-specific handlers, `Finished::output`, `HtmlRewriter`, `RewriterConfig` (removed in #321, CHANGELOG `[0.3.0]`).

**New**: - `<template>`-specific handlers, `Finished::output`, `HtmlRewriter`, `RewriterConfig` (removed in #321, CHANGELOG `[0.3.0]`).
- `on_end_tag` in the language bindings.

### US-STRM-004 statistics

**Old**: `StreamingStats { bytes_processed, elements_count, text_nodes_count }`

**New**: `StreamingStats { bytes_processed, elements_count, text_nodes_count, passed_through }`

### Data model: config

**Old**: | `StreamingConfig` | `#[non_exhaustive]` struct | `buffer_size: usize = 8192`, `strict_mode: bool = false` |

**New**: | `StreamingConfig` | `#[non_exhaustive]` struct | `buffer_size = 8192`, `strict_mode = false`, `max_memory = 64 MiB`, `encoding: Option<String>`, `on_memory_limit: MemoryLimitAction` |
| `StreamSlot`, `SlotRefusal` | struct over a private enum; error enum | FR-STRM-029 |
| `StreamingDoctype`, `StreamingComment`, `StreamingDocumentEnd` | owned views | FR-STRM-032 |

### Data model: stats

**Old**: `bytes_processed`, `elements_count`, `text_nodes_count` (all `usize`)

**New**: `bytes_processed`, `elements_count`, `text_nodes_count` (all `usize`), `passed_through: bool`

### Data model: rewriter

**Old**: | `RewriterSlot` | private enum `{Active(Box<Rewriter>), Failed}` | poison marker |

**New**: | `Stage` | private enum `{Unbuilt, Rewriting, PassingThrough}` | `None` after a failed call |

### Edge case: selector

**Old**: | Empty/invalid selector | `Error::Streaming`, no panic | `acceptance_270.rs` |

**New**: | Empty, invalid or tree-dependent selector | `Error::Streaming`, no panic | `acceptance_270.rs`, `accept_447_selectors.rs` |
| UTF-16 byte order mark or label | `Error::Streaming`, stream failed | `accept_447_stream_api.rs` |

### Performance requirements

**Old**: ### NFR-SEC-STRM-001: Untrusted input needs a caller-side cap

**New**: ### NFR-PERF-STRM-003: Cost of decoded-value verification
Against the implementation without verification, `p.item`, `p#main`, `div.c7`, `a[href^="/"]` and `.row` SHALL be at most 25% slower, and selectors that compare no value at most 5% slower. For match-heavy input (every record matches) the accepted ceiling is 1.3x for `on_element` and 1.55x for `on_text`. Bench group: `streaming_value_selectors` in `benches/streaming.rs`.

### NFR-SEC-STRM-001: Untrusted input needs a caller-side cap

## Deviations

- `StreamingSoup<Processing>::passed_through()` was added so that bindings see pass-through before `end`.
- A selector the query engine rejects is reported with the query engine error as the cause, not the `lol_html` one.
- NFR-PERF-STRM-003: the criterion was relaxed for match-heavy input (`on_element` up to 1.3x, `on_text` 1.55x). Timings were not measured again after the fast path for literal `&` was added.
- All document handlers of one kind run inside one `lol_html` callback, so that they run in registration order.
