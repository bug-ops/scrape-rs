---
tags: [sdd, delta, release]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# release: streaming-xml-backlog

## MODIFIED

### FR-REL-011: Idempotent ordered npm publication

**Old**: WHEN publishing to npm THE workflow SHALL publish `@fast-scrape/node-linux-x64-gnu`, then every other platform package, then `@fast-scrape/node` last, each with `--access public --provenance`, skipping a name@version that `npm view` already reports and stopping on any other failure before the main package.

**New**: WHEN publishing to npm THE workflow SHALL publish `@fast-scrape/node-linux-x64-gnu`, then every other platform package, then `@fast-scrape/node` last, each with `--access public --provenance` through `scripts/npm-publish-once.sh`, which the WASM publication uses too: it skips a name@version that `npm view` already reports and stops on any other failure before the main package. The publish jobs check out only `scripts`, without persisted credentials.

### NFR-PERF-REL-001

**Old**: The release job SHALL warn when the WASM bundle exceeds 1,310,720 bytes; `analyze-size.sh` fails above it.

**New**: The release job SHALL warn when the WASM bundle exceeds 1,441,792 bytes; `analyze-size.sh` fails above it.

### Edge case: size

**Old**: | WASM over 1,310,720 bytes |

**New**: | WASM over 1,441,792 bytes |

## Deviations

- The size budget went from 1,310,720 to 1,441,792 bytes (approved by the user).
