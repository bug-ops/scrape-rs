---
tags: [sdd, delta, bindings-python]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# bindings-python: url-encoding-streaming-handlers

Issues #453-#459 and #461-#464.

## MODIFIED

### FR-PY-033: Streaming rewriter

**Old**: WHEN a `StreamingSoup` is used THE SYSTEM SHALL register `on_element` and `on_text` handlers before the first `write`, return rewritten bytes from `write` and `end`, and escape inserted content unless `html=True`. A handler exception SHALL propagate unchanged and end the stream; an awaitable returned by a handler raises `TypeError`; late registration, a re-entrant call, and use after `end` or a failure raise with the `StreamSlot` messages (FR-STRM-029), and a `StreamingElement` used after its callback raises; a selector the stream rejects (FR-STRM-007, FR-STRM-033) raises `ValueError`.

**New**: WHEN a `StreamingSoup` is used THE SYSTEM SHALL register `on_element`, `on_text` and `on_end_tag` handlers before the first `write`, return rewritten bytes from `write` and `end`, and escape inserted content unless `html=True`. A handler exception SHALL propagate unchanged and end the stream; an awaitable returned by a handler raises `TypeError`; late registration, a re-entrant call, and use after `end` or a failure raise with the `StreamSlot` messages (FR-STRM-029), and a `StreamingElement` used after its callback raises; `on_end_tag` passes a `StreamingEndTag` (`tag_name()`, `before(content, html=False)`, `after(content, html=False)`) that raises `RuntimeError` after its handler returned; a selector the stream rejects (FR-STRM-007, FR-STRM-033) raises `ValueError`.

### FR-PY-035: Streaming options and document handlers

**Old**: THE SYSTEM SHALL accept `StreamingSoup(max_memory=67108864, encoding=None, pass_through_on_memory_limit=False)`, expose the property `passed_through` (updated after every write; inside a handler, the value from before the current call) and `on_doctype`, `on_comment`, `on_document_end` with `StreamingDoctype` (`name()`, `public_id()`, `system_id()`), `StreamingComment` (`text()`, `remove()`, `replace(content, html=False)`) and `StreamingDocumentEnd` (`append(content, html=False)`). A comment or document-end object used after its handler returned raises; a doctype object stays readable.

**New**: THE SYSTEM SHALL accept `StreamingSoup(max_memory=67108864, encoding=None, pass_through_on_memory_limit=False)`, expose the property `passed_through` (updated after every write; inside a handler, the value from before the current call) and `on_doctype`, `on_comment`, `on_document_end` with `StreamingDoctype` (`name()`, `public_id()`, `system_id()`), `StreamingComment` (`text()`, `remove()`, `replace(content, html=False)`) and `StreamingDocumentEnd` (`append(content, html=False)`), and `on_pass_through` with `StreamingPassThrough` (`append(content, html=False)`), with the limits of FR-STRM-035 in the stubs. A comment, document-end or pass-through object used after its handler returned raises; a doctype object stays readable.

## Deviations

- **Added** to the streaming surface: the end tag handler (#458) and the pass-through handler (#459); see [[../../../streaming/spec]] FR-STRM-035 and FR-STRM-036.
