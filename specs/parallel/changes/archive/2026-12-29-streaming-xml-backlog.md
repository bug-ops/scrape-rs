---
tags: [sdd, delta, parallel]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# parallel: streaming-xml-backlog

## ADDED

### FR-PAR-013: Batch of bytes
WHERE features `parallel` and `encoding` are enabled, WHEN `parallel::parse_batch_bytes(documents, options, config)` is called THE SYSTEM SHALL return one `ParseResult<(Soup, EncodingReport)>` per document in input order, choosing each document's encoding on its own as `Soup::parse_bytes` does.
**Priority**: must
**Source**: `crates/scrape-core/src/parallel/batch.rs`
**Verified by**: `crates/scrape-core/tests/accept_447_bytes.rs`

## MODIFIED

### FR-PAR-012: Binding consumers surface per-document errors

**Old**: WHERE Python or Node.js call `parse_batch_with_config`, THE SYSTEM SHALL report the first failing document index (`"document {index}: {e}"`) as `ValueError` / `InvalidArg`; Python SHALL release the GIL and optionally run on a scoped pool of `n_threads`.

**New**: WHERE Python or Node.js parse a batch (`parse_batch_with_config` or `parse_batch_bytes`), THE SYSTEM SHALL report the first failing document index (`"document {index}: {e}"`) as `ValueError` / `InvalidArg`; Python SHALL release the GIL and optionally run on a scoped pool of `n_threads`.
