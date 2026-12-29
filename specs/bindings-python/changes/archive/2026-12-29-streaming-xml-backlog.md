---
tags: [sdd, delta, bindings-python]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# bindings-python: streaming-xml-backlog

## ADDED

### FR-PY-034: XML and byte input
THE SYSTEM SHALL provide `Soup.parse_xml(xml, config=None)`, `Soup.parse_fragment_bytes(data, encoding=None, *, context=None, fallback=None, config=None)` and `parse_batch_bytes(documents, encoding=None, *, fallback=None, n_threads=None, config=None)` with the core behaviour, raising `ValueError` on parse failure.
**Priority**: must
**Source**: `crates/scrape-py/src/`
**Verified by**: `crates/scrape-py/tests/test_accept_447.py`

### FR-PY-035: Streaming options and document handlers
THE SYSTEM SHALL accept `StreamingSoup(max_memory=67108864, encoding=None, pass_through_on_memory_limit=False)`, expose the property `passed_through` (updated after every write; inside a handler, the value from before the current call) and `on_doctype`, `on_comment`, `on_document_end` with `StreamingDoctype` (`name()`, `public_id()`, `system_id()`), `StreamingComment` (`text()`, `remove()`, `replace(content, html=False)`) and `StreamingDocumentEnd` (`append(content, html=False)`). A comment or document-end object used after its handler returned raises; a doctype object stays readable.
**Priority**: must
**Source**: `crates/scrape-py/src/`
**Verified by**: `crates/scrape-py/tests/test_accept_447.py`

## MODIFIED

### FR-PY-006: Parse from file

**Old**: WHEN `Soup.from_file(path: str, config=None)` is called THE SYSTEM SHALL read the file as UTF-8 text and parse it, raising `ValueError("Failed to read file: <io error>")` if reading fails.

**New**: WHEN `Soup.from_file(path, config=None)` is called with `str` or `os.PathLike[str]` THE SYSTEM SHALL read the file as UTF-8 text and parse it, raising `ValueError("Failed to read file: <io error>")` if reading fails.

### FR-PY-033: Streaming rewriter

**Old**: WHEN `StreamingSoup(max_memory=67108864)` is used THE SYSTEM SHALL register `on_element` and `on_text` handlers before the first `write`, return rewritten bytes from `write` and `end`, and escape inserted content unless `html=True`. A handler exception SHALL propagate unchanged and end the stream; an awaitable returned by a handler raises `TypeError`; late registration, use after `end` or a failure, a re-entrant call or a `StreamingElement` used after its callback raises; a selector the stream rejects raises `ValueError`.

**New**: WHEN a `StreamingSoup` is used THE SYSTEM SHALL register `on_element` and `on_text` handlers before the first `write`, return rewritten bytes from `write` and `end`, and escape inserted content unless `html=True`. A handler exception SHALL propagate unchanged and end the stream; an awaitable returned by a handler raises `TypeError`; late registration, a re-entrant call, and use after `end` or a failure raise with the `StreamSlot` messages (FR-STRM-029), and a `StreamingElement` used after its callback raises; a selector the stream rejects (FR-STRM-007, FR-STRM-033) raises `ValueError`.

## Deviations

- `context` of `parse_fragment_bytes` is keyword-only; the plan fixed no position.
- `on_end_tag` is not exposed.
