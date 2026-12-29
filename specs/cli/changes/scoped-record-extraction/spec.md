---
aliases:
  - per-record extraction
tags:
  - sdd
  - spec
  - cli
  - enhancement
created: 2026-12-29
status: draft
---

# Feature: Per-record (scoped) extraction in the CLI

> [!info] Metadata
> **Priority**: P2, enhancement. Flag names are not decided.

## 1. Overview
### Problem Statement
The CLI cannot select fields relative to a repeated element. `-s` runs each selector over the whole document, and CSV or JSON consumers pair results by index, so one missing field silently misaligns every later record: with three products where one has no price, Gadget gets the price `$5.00` and Doohickey gets an empty one. The `-o html` re-parse loop costs O(records x fields) processes and fails for table rows. `-a` applies to all selectors, so fields cannot take different attributes.

`scrape-core` already has scoped queries on an element, and cheerio, BeautifulSoup and `scraper` offer them as library APIs.

### Goal
One `scrape` call returns one record per matched scope element, with named fields evaluated inside it.

### Out of Scope
A query language, config or schema files, nested records, type conversion, URL resolution, network changes.

## 2. User Stories
### US-001: Records that stay aligned
AS A CLI user I WANT fields grouped by the element that contains them SO THAT a missing field cannot shift values.

```
GIVEN three product elements where the second has no price
WHEN records are extracted with a product scope and fields name and price
THEN three records are printed and only the second has a null price
```

### US-002: Table rows
```
GIVEN a table with a missing cell in one row
WHEN rows are the scope and cells are fields
THEN each row yields one record with that row's values
```

### US-003: Attributes per field
```
GIVEN product elements with a link
WHEN one field takes text and another takes href
THEN each record holds both values
```

## 3. Functional Requirements
### FR-001
WHEN a scope selector and named field selectors are given THE SYSTEM SHALL emit one record per scope match, in document order.
**Priority**: must

### FR-002
WHEN a field selector is evaluated THE SYSTEM SHALL match only descendants of the current scope element and take the first match in document order.
**Priority**: must

### FR-003
WHEN a field has no match THE SYSTEM SHALL keep the field in the record as `null` (JSON) or an empty cell (CSV).
**Priority**: must

### FR-004
THE SYSTEM SHALL output records as one JSON object per record, and as one CSV row per record with fields in command-line order.
**Priority**: must

### FR-005
WHEN a field requests an attribute THE SYSTEM SHALL take that attribute for that field only, and `null` when it is absent.
**Priority**: should

### FR-006
WHEN no scope element matches THE SYSTEM SHALL exit 1; WHEN a selector is invalid or unsupported THE SYSTEM SHALL exit 2.
**Priority**: must

### FR-007
WHEN the record options are not used THE SYSTEM SHALL behave exactly as before.
**Priority**: must

## 4. Non-Functional Requirements
### NFR-PERF-001
One parse per document; field selectors compiled once per run; output rendered record by record.

### NFR-SEC-001
No network or cryptography changes; terminal escaping and parse limits apply to record output as to other output.

## 5. Edge Cases
| Scenario | Expected behaviour |
|---|---|
| Field matches several elements | first match |
| All fields of a record missing | record still emitted, exit 0 |
| Nested scope matches | one record each; content may repeat |
| Duplicate field name, or field without `=` | exit 4, as for `-s` today |
| Several input files | records carry the file, consistent with today's multi-file output |
| Combined with `--stream` | rejected (stream mode does not build a tree) |

## 6. Success Criteria
| ID | Metric | Target |
|----|--------|--------|
| SC-001 | Misaligned values on the three-product and table fixtures | 0 |
| SC-002 | Processes needed to extract N records | 1 |

## 7. Agent Boundaries
- **Always**: keep existing output unchanged; update `CHANGELOG.md`.
- **Ask first**: new dependencies; `scrape-core` public API changes.
- **Never**: add a query language or config files.

## 8. Open Questions
- [NEEDS CLARIFICATION: flag design. Proposal A: a new scope flag (e.g. `--each 'li.product'`) reusing `-s` for fields. Proposal B: separate scope and field flags, leaving `-s` untouched]
- [NEEDS CLARIFICATION: per-field attribute syntax (e.g. a suffix such as `url=a@href`, or a repeatable field-to-attribute flag); any suffix must not be ambiguous with CSS selector syntax. How does a global `-a` interact?]
- [NEEDS CLARIFICATION: may a field read the scope element itself (e.g. its own attribute), for instance through `:scope`?]
- [NEEDS CLARIFICATION: JSON shape: one array, or one object per line? How are multi-file results wrapped?]
- [NEEDS CLARIFICATION: are `text` and `html` output formats supported in record mode, and what do `-1`, `--strip`, `--separator` and `-0` do?]
