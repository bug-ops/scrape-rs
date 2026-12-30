---
tags: [sdd, delta, dom]
created: 2026-12-30
status: merged
related: ["[[../../spec]]"]
---

# dom: gated-release-cli-records

## ADDED

### FR-DOM-034: Cached positions of state attributes
THE SYSTEM SHALL find the `id`, `class`, `lang`, `xml:lang`, `contenteditable` and `disabled` attributes of an element in constant time, whatever the number of its attributes, so that `:lang()` and the form states do not rescan attribute lists.
**Priority**: should
**Source**: `crates/scrape-core/src/dom/attributes.rs`
**Verified by**: `dom/attributes.rs` unit test; `crates/scrape-core/tests/accept_state_scaling*.rs`
