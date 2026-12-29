---
aliases:
  - per-record extraction plan
tags:
  - sdd
  - plan
  - cli
created: 2026-12-29
status: draft
related:
  - "[[cli/changes/scoped-record-extraction/spec]]"
---

# Technical Plan: Per-record extraction

> [!info] References
> **Spec**: [[cli/changes/scoped-record-extraction/spec]]

## 1. Architecture

Add a record mode to `scrape-cli` on top of the existing scoped queries of `scrape-core`. No core change is expected.

```mermaid
graph TD
    A[args: scope and fields] --> B[compile selectors once]
    B --> C[parse document]
    C --> D[scope matches]
    D --> E[per record: first match of each field]
    E --> F[JSON or CSV writer]
```

| Decision | Choice | Rationale | Alternative |
|---|---|---|---|
| Evaluation | `CompiledSelector::compile`, then `Soup::select_compiled` for the scope and `Tag::find_compiled` per field | exists in `crates/scrape-core/src/tag.rs` and `soup.rs`; no per-record parsing | re-parsing fragments (breaks table rows) |
| Mode | new variant beside the single and named selections in `extract.rs` | existing paths stay unchanged | changing `-s` semantics (breaking) |
| Rendering | lazy, one record at a time | nested scopes repeat content | collecting all values first |
| Field order | command line | matches the record definition | alphabetical |

Scoped queries include only descendants of the scope element; `:scope` stands for that element.

## 2. Project Structure

```
crates/scrape-cli/src/
├── args.rs          (new options, validation, conflicts)
├── extract.rs       (record selection and lazy record results)
├── output/json.rs   (record objects)
├── output/csv.rs    (header from field names, one row per record)
└── output/mod.rs    (dispatch)
crates/scrape-cli/tests/  (new record-mode tests)
README and CHANGELOG.md
```

## 3. Data Model

Illustrative shape; names follow the flag decision.

```rust
struct Field { name: String, selector: CompiledSelector, source: FieldSource }
enum FieldSource { Text, Attribute(String) }
struct RecordQuery { scope: CompiledSelector, fields: Vec<Field> } // fields non-empty
type Record<'a> = Vec<(&'a str, Option<String>)>;
```

Make invalid combinations unrepresentable: record mode is its own query variant, not extra flags read by the other modes.

## 4. CLI Design

Flag names and attribute syntax are open (see spec section 8). Decide them first.

## 5. Security

Input validation: selectors and field names are validated before any input is read. Record output goes through the same terminal escaping as other output. CSV values starting with `=` stay a documented spreadsheet risk, as today.

## 6. Testing Strategy

| Level | What to test |
|---|---|
| Unit | field parsing, duplicates, missing `=`, option conflicts |
| Integration | missing field, table rows, per-field attribute, nested scopes, no scope match, several files, CSV header and empty cells |
| Regression | existing CLI tests pass unchanged |

## 7. Performance

One parse per document and O(records x fields) scoped scans in one process. Each field scan walks the scope subtree, so deeply nested scope matches cost more; parse limits bound this.

## 8. Rollout

Additive feature in a minor release. Update the README, `--help` and the skill from [[agent-skill/spec]] (its record loop becomes obsolete, and its flag coverage check will require the new flags).

## 9. Risks / Open Questions

| Risk | Mitigation |
|---|---|
| Flag design hard to change after release | settle the open questions before coding |
| Ancestor parts of a field selector may match outside the scope (standard `querySelectorAll` rule: `scrape-core` filters descendants of the scope but matches against the whole document) | document and test it |
| Attribute syntax collides with CSS | prefer a separate flag if a suffix is ambiguous |

Carried markers: flag design, attribute syntax and `-a` interaction, reading the scope element, JSON shape and multi-file wrapping, supported formats and text flags.

## 10. Contracts

| Item | Preconditions | Postconditions | Undefined behaviour |
|---|---|---|---|
| record-mode invocation | a scope selector and at least one uniquely named field | one record per scope match in document order, every field present; exit 0 with records, 1 without a scope match, 2 on selector, I/O or parse-limit errors, 4 on invalid field definitions | none intended |

No new public library API.
