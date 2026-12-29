---
tags: [sdd, delta, parser]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# parser: resource-bounds

PR #474. Recorded after the merge; the old wording is in git history.

## ADDED

- **FR-PARSE-041** to **FR-PARSE-045**: attribute and node limits, stop at a passed limit, parse time with distinct names, byte order mark.

## MODIFIED

- **FR-PARSE-005, 008, 015, 031, 032** and **NFR-PERF-PARSE-001**: new limits and error variants, piecewise feeding, `max_depth` stops the parse.
