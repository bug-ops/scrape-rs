---
tags: [sdd, delta, cli]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# cli: resolve-docs-charset-backlog

PR #473. Recorded after the merge; the old wording is in git history.

## MODIFIED

- **FR-CLI-040**: the charset of a `Content-Type` header with non-ASCII bytes is read from its bytes; before, such a header yielded no charset.
- **FR-CLI-010**: without the `url` feature the `--interactive` help mentions no URL.
