---
tags: [sdd, delta, bindings-node]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# bindings-node: streaming-xml-backlog

## ADDED

### FR-NODE-029: XML and byte input
THE SYSTEM SHALL provide `Soup.parseXml(xml, config?)`, `Soup.parseFragmentBytes(data, options?, context?, config?)` and `parseBatchBytes(documents, options?, config?)` with the core behaviour.
**Priority**: must
**Source**: `crates/scrape-node/src/`
**Verified by**: `crates/scrape-node/tests/accept_447.test.js`

### FR-NODE-030: Constructors require new
WHEN `Soup` or `StreamingSoup` is called without `new` THE SYSTEM SHALL throw `TypeError: Class constructor <name> cannot be invoked without 'new'` and create no native object.
**Priority**: must
**Source**: `crates/scrape-node/src/` (`error.rs`)
**Verified by**: `crates/scrape-node/tests/accept_447.test.js`

## MODIFIED

### FR-NODE-014: Attributes and classes

**Old**: WHEN `get(name)` or `attr(name)` (alias) is called THE SYSTEM SHALL return the value or `null`; `hasAttr`, `hasClass`, `classes`, and `attrs` (plain object copy of the attribute map, key order unspecified) SHALL behave as in core.

**New**: WHEN `get(name)` or `attr(name)` (alias) is called THE SYSTEM SHALL return the value or `null`; `hasAttr`, `hasClass`, `classes`, and `attrs` (plain object copy of the attribute map, key order unspecified) SHALL behave as in core. An attribute named `__proto__` SHALL be an own data property of `attrs` that leaves the prototype unchanged.

### FR-NODE-027: Streaming rewriter

**Old**: WHEN `new StreamingSoup({ maxMemory? })` is used THE SYSTEM SHALL register `onElement` and `onText` handlers before the first `write`, return rewritten bytes from `write` and `end`, and escape inserted content unless `{ html: true }`. A thrown value SHALL propagate unchanged and end the stream; a returned promise or thenable raises `TypeError`; late registration, use after `end` or a failure, a re-entrant call or an element used after its callback throws. A stream dropped without `end()` SHALL be collectable with its handlers. A rejected selector throws with code `InvalidArg`.

**New**: WHEN `new StreamingSoup({ maxMemory?, encoding?, passThroughOnMemoryLimit? })` is used THE SYSTEM SHALL register `onElement`, `onText`, `onDoctype`, `onComment` and `onDocumentEnd` handlers before the first `write`, return rewritten bytes from `write` and `end`, escape inserted content unless `{ html: true }`, and expose the getter `passedThrough`, updated after every write. A thrown value SHALL propagate unchanged and end the stream; a returned promise or thenable raises `TypeError`; late registration, a re-entrant call and use after `end` or a failure throw with the `StreamSlot` messages (FR-STRM-029), and an element, comment or document-end object used after its callback throws. A refused registration SHALL NOT retain the handler. A stream dropped without `end()` SHALL be collectable with its handlers. A rejected selector throws with code `InvalidArg`.

## Deviations

- `onEndTag` is not exposed.
