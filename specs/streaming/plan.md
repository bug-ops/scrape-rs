---
tags: [sdd, plan, streaming]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[tasks]]", "[[../product/SRS]]"]
---

# Streaming HTML Parser Implementation Plan

Test paths below are relative to `crates/scrape-core/`.

## Architecture

```mermaid
graph TD
    User[Caller] -->|on_element / on_text / on_end_tag| Idle[StreamingSoup Idle]
    Idle -->|start / start_with_output| Proc[StreamingSoup Processing]
    Proc -->|write / write_all| RW[lol_html send HtmlRewriter]
    RW -->|selector match| H[handlers.rs boxed closures]
    H --> El[StreamingElement wrapper]
    RW -->|rewritten bytes| Sink[Sink FnMut bytes]
    Proc -->|end| Fin[StreamingSoup Finished]
    Fin --> Stats[StreamingStats]
    Cfg[StreamingConfig] --> Idle
    Err[Error: Streaming / StreamingMemoryLimit / HandlerError / InvalidStreamingState] -.-> Proc
```

## Key Design Decisions

| Decision | What the code does | Why (as documented) | File |
|----------|--------------------|---------------------|------|
| Typestate `Idle/Processing/Finished` with sealed `private::Sealed { type Data }` | `StreamingSoup<S>` holds `S::Data`, different data per state | Compile-time lifecycle; no runtime state flag | `streaming/parser.rs` |
| Handlers stored until start | `Vec<Registration>` in `IdleData`, rewriter built only in `start_with_output` | `lol_html` needs full `Settings` up front; one persistent rewriter keeps handlers across chunks (fix #270) | `parser.rs`, `handlers.rs` |
| `lol_html::send` types | `Settings::new_send`, `SendHandlerTypes`, `Box<dyn FnMut + Send>` | Handlers and processor are `Send` | `parser.rs`, `handlers.rs` |
| `RewriterSlot::{Active, Failed}` | `take()` moves the rewriter out; only restored after a successful write | `lol_html` panics when reused after a fatal error | `parser.rs` |
| Error unwrapping | `rewriting_error` downcasts `ContentHandlerError` to `scrape_core::Error`, else `Streaming` or `StreamingMemoryLimit` | Handler errors reach the caller unchanged | `parser.rs` |
| End-tag handler via element hook | Element handler pushes a per-element end-tag closure; shared handler in `Arc<Mutex>` | `lol_html` installs end-tag hooks per element only | `parser.rs:end_tag_handler` |
| Counters as `Arc<AtomicUsize>` (Relaxed) | Handlers increment; `end()` loads | Counters cross the `Send` closure boundary | `parser.rs` |
| Buffer preallocation clamp 1 MiB | `buffer_size.min(1<<20).min(max_memory / 4)` | Avoid huge eager allocation, and leave room under the limit, which counts the preallocation (#454) | `parser.rs` |
| Element wrapper | `StreamingElement` delegates 1:1 to `lol_html::send::Element`; `ContentType` mirrors upstream | Stable API independent of upstream | `element.rs` |
| Shared decoded start tag | `StartTags` behind `Arc<Mutex>`, keyed by source position, freed when `write` returns | One decode per tag for all verifications (#455); a single combined handler would lose the `lol_html` prefilter | `selector.rs` |
| Pass-through hook | `lol_html` bail-out handler; a handler error goes into a slot beside the sink and is returned by `write`/`end` | The hook has no error path (#459) | `parser.rs`, `document.rs` |
| Output discarded by default | `start()` = `start_with_output(|_| {})` | Callers that only observe do not pay for buffering | `parser.rs` |

## Project Structure

```
crates/scrape-core/src/streaming/
  mod.rs        module docs, re-exports (config, element, parser, pub(crate) handlers)
  config.rs     StreamingConfig {buffer_size, strict_mode, max_memory}
  element.rs    StreamingElement, ContentType
  handlers.rs   ElementFn, TextFn, EndTagFn, Handler, Registration (pub(crate) module)
  parser.rs     StreamingSoup<S>, state::*, StreamingStats, RewriterSlot
crates/scrape-core/tests/streaming.rs        integration (element, mutation, stats)
crates/scrape-core/tests/acceptance_270.rs   chunk split, text/end-tag, poisoning, Send
crates/scrape-core/benches/streaming.rs      init/registration/transition/write benchmarks
crates/scrape-core/benches/streaming_memory.rs  streaming vs single-shot throughput
```

## API Design

```rust
StreamingSoup::<Idle>::new() / with_config(StreamingConfig)
  .on_element(sel, FnMut(&mut StreamingElement) -> Result<()> + Send + 'static) -> Result<&mut Self>
  .on_text(sel, FnMut(&str) -> Result<()> ...)      .on_end_tag(sel, FnMut(&mut StreamingEndTag) -> Result<()> ...)
  .on_pass_through(FnOnce(&mut StreamingPassThrough) -> Result<()> ...)
  .start() / .start_with_output(impl FnMut(&[u8]) + Send + 'static) -> StreamingSoup<Processing>
StreamingSoup::<Processing>::write(&[u8]) / write_all(Iterator<&[u8]>) -> Result<()> ; end(self) -> Result<StreamingSoup<Finished>>
StreamingSoup::<Finished>::stats(&self) -> &StreamingStats
```

## Testing Strategy

- Unit: `config.rs` (default, builder), `parser.rs` (new, with_config, transitions, multi-handler registration, invalid selector, oversized buffer, write_all, stats default), `element.rs` (ContentType equality only).
- Integration `tests/streaming.rs`: element handler, six insertion methods x two content types via `start_with_output`, attribute set/remove, multi-chunk, selector specificity, error propagation, empty selector, no handlers, stats accumulation.
- Acceptance `tests/acceptance_270.rs`: split tags, text across chunks, end tags, poisoning, invalid selectors, sink output, `Send`.
- Doc-tests: `mod.rs`, `StreamingSoup`, `on_element`, `on_text`, `on_end_tag`, `start_with_output`, `write`.
- Gaps: strict mode, `remove`/`remove_and_keep_content`, `attributes()`, meta-charset, memory growth, `compile_fail` typestate tests.

## Contracts: `MissingEndTag`

| Precondition | Postcondition | Undefined behaviour |
|---|---|---|
| one of the six edits of FR-STRM-037 on an element that can have content | an end tag of its name closes it and the output is as before, or `write` / `end` returns `MissingEndTag` and the stream is failed | output passed to the sink before the error; the caller discards it |

## Performance

Streaming avoids building a DOM but is not O(1) memory (nesting stack, unterminated tokens). Criterion benches measure throughput and init overhead; none asserts memory. Per-element cost includes an atomic increment and a boxed closure call; `tag_name`, `get_attribute`, `attributes` allocate `String`s.

## Security

- Parser memory is limited by `max_memory` (64 MiB by default); input size is not limited.
- `set_attribute` / `ContentType::Html` insert unescaped markup by design; callers own sanitisation.
- No `unsafe`; no cryptography; no I/O.

## Constitution Compliance

| Rule | Status |
|------|--------|
| `unsafe_code = deny` | Compliant (none in `streaming/`) |
| No `unwrap`/`expect` outside tests | Compliant in library code; doc-test of `start_with_output` uses `unwrap` (doc code) |
| `missing_docs = warn` | Public items documented; `Handler`, `IdleData`, `ProcessingData` are `pub` types with doc comments of varying depth |
| pedantic + nursery clippy | Enforced in CI; no `expect`s found in module |
| PQC | N/A (no cryptography) |

## Risks

| Risk | Impact | Mitigation |
|------|--------|-----------|
| Memory limit reached by input without optional end tags | stream fails | raise `max_memory` |
| `lol_html` major upgrade changes `send` API | Build break | Wrapper isolates public API; `lol_html = "3.0"` pinned in `Cargo.toml:26` |
| Stale O(1) claims | Mis-set expectations | Fix project docs |
| Untested strict mode | Silent behavior drift | Add tests |

## Contracts

| Item | Preconditions | Postconditions | Undefined / unspecified |
|------|---------------|----------------|-------------------------|
| `StreamingConfig::new/default` | none | `buffer_size=8192`, `strict_mode=false`, `max_memory=64 MiB` | - |
| `StreamingConfig::buffer_size(n)` | any `usize` | field set; at most `min(1 MiB, max_memory / 4)` preallocated | Behavior of `0` is whatever `lol_html` does with a 0 preallocation (untested) |
| `StreamingConfig::strict_mode(b)` | none | field set | Which inputs fail is delegated to `lol_html` |
| `StreamingSoup::new/with_config` | none | `Idle`, zero handlers | - |
| `on_element/on_text/on_end_tag` | `Idle`; closure `Send + 'static` | `Ok(&mut Self)` and handler appended, or `Error::Streaming` with no registration | Handler order across kinds is registration order; behavior when several handlers match is `lol_html`'s |
| `on_pass_through` | `Idle`; closure `FnOnce + Send + 'static` | runs at most once, only with `PassThrough`, inside the call reaching the limit; on `Err` that call returns it and the stream is failed | How appended content parses when the switch falls inside a comment, tag or raw text |
| `StreamingEndTag::before/after` | inside the handler | inserts applied after it returns ([[spec]] FR-STRM-036) | Output if another handler removed or replaced the element |
| `start` / `start_with_output` | consumes `Idle` | `Processing` with a live rewriter; counters zero | Sink is called on `lol_html`'s output boundaries, which are not guaranteed to align with input chunks |
| `write(chunk)` | `Processing`, not failed | `Ok` => chunk consumed; `Err` => stream poisoned | Chunk may split any token; non-UTF-8 bytes handled by `lol_html` charset logic |
| `write_all` | as `write` | stops at first error | - |
| `end(self)` | not failed | flushed, `Finished` with stats | Output emitted during `end` goes to the sink before return |
| `stats()` | `Finished` | counters as in FR-STRM-016..018 | - |
| `StreamingElement` read methods | called inside a handler | owned `String`s | - |
| `StreamingElement::set_attribute` | valid attribute name | `Ok` and attribute set, or `Error::Streaming` | - |
| Content mutators | inside a handler | queued in rewriter output | Mutating an element after `remove()` is delegated to `lol_html` |
| `ContentType` | - | `Text` escapes, `Html` raw | - |

## Elements without an end tag (2026-12-29, #465)

`lol_html` does not infer optional end tags, so edits of the end of such an element act on an enclosing end tag or are lost (see [[spec#FR-STRM-037]]). The behaviour is documented and pinned by a test, not corrected.
