---
tags: [sdd, delta, cli]
created: 2026-12-30
status: merged
related: ["[[../../spec]]"]
---

# cli: scoped-record-extraction

## ADDED

### FR-CLI-062: Records with `--each`
WHEN `--each SELECTOR` is given THE SYSTEM SHALL emit one record per match, in document order, with the `-s` fields in command-line order. It SHALL require at least one `-s` (exit 4) and `-o json` or `-o csv` (exit 2), and conflict with `-a`, `--stream`, `-i`, `--explain` and `--json-keys` (exit 2). Without a record it SHALL exit 1, print no JSON and only the CSV header. A record whose fields are all missing still counts. Without `--each` the `-s` syntax is unchanged.
**Priority**: must
**Source**: `crates/scrape-cli/src/{args,records}.rs`
**Verified by**: `tests/accept_481_records*.rs`

### FR-CLI-063: Record fields
WHEN a field is `NAME=SELECTOR[@ATTR]` THE SYSTEM SHALL read the first match among the descendants of the record: its text, or attribute ATTR. The suffix is what follows the last `@` not preceded by a backslash and made only of letters, digits, `-`, `_`, `:` or `.`. The selector `:scope`, or an empty one before `@ATTR`, reads the record element itself. A missing element or attribute is a missing value. Ancestor parts of a field selector may match outside the record, as with `querySelectorAll`. Fields SHALL be matched once per document, not once per record, except selectors that may mention `:scope`, whose cost can grow quadratically with sibling combinators.
**Priority**: must
**Source**: `crates/scrape-cli/src/records.rs`
**Verified by**: `tests/accept_481_records*.rs` (differential against `Tag::find_compiled`)

### FR-CLI-064: Record output
WHEN records are printed as JSON THE SYSTEM SHALL write one object per line, keys in field order, `null` for a missing value, wrapped as `{"file":..,"record":{..}}` when the file name is shown; `-p` indents. As CSV it SHALL write the field names as the header, `file` first when shown, one row per record and an empty cell for a missing value. `-1` and `--limit` count records; `--strip`, `--separator` and `--exclude` apply to text fields.
**Priority**: must
**Source**: `crates/scrape-cli/src/output/{record,csv}.rs`
**Verified by**: `tests/accept_481_records*.rs`

## Record extraction (#481)

The draft spec and plan of this change are merged as FR-CLI-062 to FR-CLI-064 and the contracts of `cli/plan.md`. Decisions on the draft's open questions:

- Flags: `--each SELECTOR` reusing `-s` for the fields.
- Attribute per field: an `@ATTR` suffix; `-a` conflicts with `--each`.
- The record element is read through `:scope` or an empty selector before `@ATTR` (the draft allowed descendants only).
- JSON is one object per line, with `{"file","record"}` when the file name is shown; text and HTML formats are rejected.
