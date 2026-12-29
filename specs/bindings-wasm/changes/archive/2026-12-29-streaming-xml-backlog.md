---
tags: [sdd, delta, bindings-wasm]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# bindings-wasm: streaming-xml-backlog

## ADDED

### FR-WASM-027: XML and byte input
THE SYSTEM SHALL provide `Soup.parseXml(xml, config?)`, `Soup.parseFragmentBytes(data, options?, context?, config?)` and `parseBatchBytes(documents, options?, config?)` with the core behaviour; the batch is sequential.
**Priority**: must
**Source**: `crates/scrape-wasm/src/`
**Verified by**: `crates/scrape-wasm/tests/accept_447.test.mjs`

## MODIFIED

### FR-WASM-012: Attributes and classes

**Old**: WHEN `get(name)` / `attr(name)` (alias), `hasAttr`, `hasClass`, `classes` and `attrs` are used THE SYSTEM SHALL return the value or `undefined`, booleans, class tokens, and a fresh plain `Object` of attributes (key insertion follows `HashMap` order; `Reflect::set` failures are silently ignored).

**New**: WHEN `get(name)` / `attr(name)` (alias), `hasAttr`, `hasClass`, `classes` and `attrs` are used THE SYSTEM SHALL return the value or `undefined`, booleans, class tokens, and a fresh plain `Object` of attributes (key insertion follows the attribute map order). An attribute named `__proto__` SHALL be an own data property that leaves the prototype unchanged.

### FR-WASM-022: Build profile

**Old**: WHEN a release build runs THE SYSTEM SHALL build with `wasm-pack build --target web --release` and `wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int`; `scripts/analyze-size.sh` SHALL verify the bundle stays under 1,310,720 bytes.

**New**: WHEN a release build runs THE SYSTEM SHALL build with `wasm-pack build --target web --release` and `wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int`; `scripts/analyze-size.sh` SHALL verify the bundle stays under 1,441,792 bytes.

### FR-WASM-026: Streaming rewriter

**Old**: WHEN `new StreamingSoup({ maxMemory? })` is used THE SYSTEM SHALL register `onElement` and `onText` handlers before the first `write`, return rewritten bytes from `write` and `end`, and escape inserted content unless `{ html: true }`. A thrown value SHALL propagate unchanged and end the stream; a returned promise or thenable raises `TypeError`; late registration, use after `end` or a failure, a re-entrant call or an element used after its callback throws. A stream dropped without `end()` SHALL be collectable with its handlers.

**New**: WHEN `new StreamingSoup({ maxMemory?, encoding?, passThroughOnMemoryLimit? })` is used THE SYSTEM SHALL register `onElement`, `onText`, `onDoctype`, `onComment` and `onDocumentEnd` handlers before the first `write`, return rewritten bytes from `write` and `end`, escape inserted content unless `{ html: true }`, and expose the getter `passedThrough`, updated after every write. A thrown value SHALL propagate unchanged and end the stream; a returned promise or thenable raises `TypeError`; late registration, a re-entrant call and use after `end` or a failure throw with the `StreamSlot` messages (FR-STRM-029), and an element, comment or document-end object used after its callback throws. A stream dropped without `end()` SHALL be collectable with its handlers.

### NFR-PERF-WASM-001

**Old**: The release bundle SHALL stay under 1,310,720 bytes (1280 KiB; 1,288,868 bytes measured)

**New**: The release bundle SHALL stay under 1,441,792 bytes (1408 KiB; 1,356,797 bytes measured)

### SC-WASM-004

**Old**: - SC-WASM-004: release bundle below 1,310,720 bytes.

**New**: - SC-WASM-004: release bundle below 1,441,792 bytes.

## Deviations

- The size budget went from 1,310,720 to 1,441,792 bytes (approved by the user), for the XML parser.
- `onEndTag` is not exposed.
