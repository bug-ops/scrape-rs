---
tags: [sdd, delta, bindings-wasm]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# bindings-wasm: url-encoding-streaming-handlers

Issues #453-#459 and #461-#464.

## MODIFIED

### FR-WASM-026: Streaming rewriter

**Old**: WHEN `new StreamingSoup({ maxMemory?, encoding?, passThroughOnMemoryLimit? })` is used THE SYSTEM SHALL register `onElement`, `onText`, `onDoctype`, `onComment` and `onDocumentEnd` handlers before the first `write`, return rewritten bytes from `write` and `end`, escape inserted content unless `{ html: true }`, and expose the getter `passedThrough`, updated after every write. A thrown value SHALL propagate unchanged and end the stream; a returned promise or thenable raises `TypeError`; late registration, a re-entrant call and use after `end` or a failure throw with the `StreamSlot` messages (FR-STRM-029), and an element, comment or document-end object used after its callback throws. A stream dropped without `end()` SHALL be collectable with its handlers.

**New**: WHEN `new StreamingSoup({ maxMemory?, encoding?, passThroughOnMemoryLimit? })` is used THE SYSTEM SHALL register `onElement`, `onText`, `onEndTag`, `onDoctype`, `onComment`, `onDocumentEnd` and `onPassThrough` handlers before the first `write`, return rewritten bytes from `write` and `end`, escape inserted content unless `{ html: true }`, and expose the getter `passedThrough`, updated after every write. A thrown value SHALL propagate unchanged and end the stream; a returned promise or thenable raises `TypeError`; late registration, a re-entrant call and use after `end` or a failure throw with the `StreamSlot` messages (FR-STRM-029), and an element, comment or document-end object used after its callback throws; `onEndTag` passes a `StreamingEndTag` (`tagName()`, `before`, `after`) and `onPassThrough` a `StreamingPassThrough` (`append`), with the limits of FR-STRM-035 in the declarations, which throw `the end tag can only be used inside its handler` and `the pass-through can only be used inside its handler` afterwards. A stream dropped without `end()` SHALL be collectable with its handlers.

## Deviations

- **Added** to the streaming surface: the end tag handler (#458) and the pass-through handler (#459); see [[../../../streaming/spec]] FR-STRM-035 and FR-STRM-036.

- WASM holds the new handlers in its `holdHandlers` table so that they live as long as the stream.
