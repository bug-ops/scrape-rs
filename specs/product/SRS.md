---
tags: [sdd, srs, product]
created: 2026-12-20
status: reverse-engineered
related: ["[[BRD]]", "[[NFR]]", "[[traceability]]", "[[findings]]"]
---

# SRS: scrape-rs Software Requirements Specification

Structured after ISO/IEC/IEEE 29148:2018. Requirement statements live in the per-capability specs and keep their IDs unchanged; this document is the index and the system-level frame.

## 1. Introduction

### 1.1 Purpose
Define the externally observable behaviour of scrape-rs 0.4.0 as implemented.

### 1.2 Scope
An HTML5 parsing and CSS-selector querying core (Rust), a CLI, and Python, Node.js and WebAssembly bindings. See [[BRD]].

### 1.3 Definitions

| Term | Meaning |
|---|---|
| Soup | Parsed document handle (`scrape_core::Soup`) |
| Tag | Borrowed view of one element node |
| Typestate | `Document<Building/Queryable/Sealed>` lifecycle marker |
| EARS | Easy Approach to Requirements Syntax |

## 2. Overall Description

### 2.1 Product perspective

```mermaid
graph TD
  CORE[scrape-core]
  CLI[scrape-cli] --> CORE
  PY[scrape-py] --> CORE
  NODE[scrape-node] --> CORE
  WASM[scrape-wasm] --> CORE
  CORE --> H5[html5ever]
  CORE --> SEL[selectors / cssparser]
  CORE -. streaming .-> LOL[lol_html]
  CORE -. parallel .-> RAY[rayon]
```

### 2.2 Feature flags (scrape-core)

| Feature | Effect |
|---|---|
| `parallel` | rayon batch parsing |
| `streaming` | lol_html streaming parser |
| `full` | all of the above |

### 2.3 Constraints and assumptions
See [[BRD]] sections 7-8 and [[constitution]].

## 3. Specific Requirements

### 3.1 Functional requirements by capability

| Capability | FR range | Count | Spec |
|---|---|---|---|
| dom | FR-DOM-001 .. FR-DOM-033 | 32 | [[../dom/spec]] |
| parser | FR-PARSE-001 .. FR-PARSE-045 | 45 | [[../parser/spec]] |
| query | FR-QRY-001 .. FR-QRY-047 | 47 | [[../query/spec]] |
| soup-api | FR-SOUP-001 .. FR-SOUP-046 | 46 | [[../soup-api/spec]] |
| streaming | FR-STRM-001 .. FR-STRM-037 | 37 | [[../streaming/spec]] |
| parallel | FR-PAR-001 .. FR-PAR-013 | 11 | [[../parallel/spec]] |
| cli | FR-CLI-001 .. FR-CLI-061 | 61 | [[../cli/spec]] |
| bindings-python | FR-PY-001 .. FR-PY-035 | 35 | [[../bindings-python/spec]] |
| bindings-node | FR-NODE-001 .. FR-NODE-030 | 30 | [[../bindings-node/spec]] |
| bindings-wasm | FR-WASM-001 .. FR-WASM-027 | 27 | [[../bindings-wasm/spec]] |
| build-ci | FR-CI-001 .. FR-CI-038 | 38 | [[../build-ci/spec]] |
| release | FR-REL-001 .. FR-REL-027 | 27 | [[../release/spec]] |

Total: 436 functional requirements.

### 3.2 External interfaces

| Interface | Contract |
|---|---|
| Rust API | `scrape-core` public items re-exported in `lib.rs` ([[../soup-api/spec]]) |
| CLI | flags, exit codes, output formats ([[../cli/spec]]) |
| Python | `fast-scrape` package, `.pyi` stubs ([[../bindings-python/spec]]) |
| Node.js | `@fast-scrape/node`, `index.d.ts` ([[../bindings-node/spec]]) |
| WASM | `@fast-scrape/wasm`, wasm-bindgen types ([[../bindings-wasm/spec]]) |
| Cross-binding | [[../bindings-python/parity-matrix]] |

### 3.3 Non-functional requirements
See [[NFR]] (116 requirements).

### 3.4 Process and tooling requirements
[[../build-ci/spec]] and [[../release/spec]].

## 4. Verification

Coverage of requirements by tests is in [[traceability]]. Defects and documentation mismatches are in [[findings]].

## 5. Requirement Index

### dom

- [[../dom/spec#FR-DOM-001|FR-DOM-001]] Arena allocation order (must)
- [[../dom/spec#FR-DOM-002|FR-DOM-002]] Checked arena access (must)
- [[../dom/spec#FR-DOM-003|FR-DOM-003]] Opaque node handle (must)
- [[../dom/spec#FR-DOM-004|FR-DOM-004]] Node kinds (must)
- [[../dom/spec#FR-DOM-005|FR-DOM-005]] Node kind accessors (must)
- [[../dom/spec#FR-DOM-006|FR-DOM-006]] Linked node structure with read-only kind (must)
- [[../dom/spec#FR-DOM-007|FR-DOM-007]] Element node derives its tag id (must)
- [[../dom/spec#FR-DOM-008|FR-DOM-008]] Tag interning (must)
- [[../dom/spec#FR-DOM-009|FR-DOM-009]] Tag canonical name (must)
- [[../dom/spec#FR-DOM-010|FR-DOM-010]] Tag id is one byte (should)
- [[../dom/spec#FR-DOM-011|FR-DOM-011]] Sealed lifecycle states (must)
- [[../dom/spec#FR-DOM-012|FR-DOM-012]] One-way state transitions (must)
- [[../dom/spec#FR-DOM-013|FR-DOM-013]] Mutators only while building, and only in the crate (must)
- [[../dom/spec#FR-DOM-014|FR-DOM-014]] Public `Document` alias and default (must)
- [[../dom/spec#FR-DOM-015|FR-DOM-015]] Construction capacity (should)
- [[../dom/spec#FR-DOM-016|FR-DOM-016]] Append child with O(1) link update (must)
- [[../dom/spec#FR-DOM-017|FR-DOM-017]] Insert before sibling (must)
- [[../dom/spec#FR-DOM-018|FR-DOM-018]] Detach from parent (must)
- [[../dom/spec#FR-DOM-019|FR-DOM-019]] Reparent children (must)
- [[../dom/spec#FR-DOM-020|FR-DOM-020]] In-place text merging (must)
- [[../dom/spec#FR-DOM-021|FR-DOM-021]] Root designation (must)
- [[../dom/spec#FR-DOM-022|FR-DOM-022]] Index is built once, at `build()` (must)
- [[../dom/spec#FR-DOM-023|FR-DOM-023]] Id lookup semantics (must)
- [[../dom/spec#FR-DOM-024|FR-DOM-024]] Class lookup semantics (must)
- [[../dom/spec#FR-DOM-025|FR-DOM-025]] Index statistics (could)
- [[../dom/spec#FR-DOM-026|FR-DOM-026]] Index only on queryable states (must)
- [[../dom/spec#FR-DOM-027|FR-DOM-027]] Template contents side table (must)
- [[../dom/spec#FR-DOM-028|FR-DOM-028]] Direct navigation is total (must)
- [[../dom/spec#FR-DOM-029|FR-DOM-029]] Lazy structural iterators (must)
- [[../dom/spec#FR-DOM-030|FR-DOM-030]] Element-only adapters (must)
- [[../dom/spec#FR-DOM-031|FR-DOM-031]] Node enumeration (should)
- [[../dom/spec#FR-DOM-033|FR-DOM-033]] Public export surface (must)

### parser

- [[../parser/spec#FR-PARSE-001|FR-PARSE-001]] Sealed parser trait (must)
- [[../parser/spec#FR-PARSE-002|FR-PARSE-002]] Default parse (must)
- [[../parser/spec#FR-PARSE-003|FR-PARSE-003]] Configured parse (must)
- [[../parser/spec#FR-PARSE-004|FR-PARSE-004]] Capacity hint (should)
- [[../parser/spec#FR-PARSE-005|FR-PARSE-005]] Parse configuration (must)
- [[../parser/spec#FR-PARSE-006|FR-PARSE-006]] HTML whitespace is ASCII (must)
- [[../parser/spec#FR-PARSE-007|FR-PARSE-007]] Soup-level blank input yields an empty document (must)
- [[../parser/spec#FR-PARSE-008|FR-PARSE-008]] Direct tree construction (must)
- [[../parser/spec#FR-PARSE-009|FR-PARSE-009]] Element names and attributes (must)
- [[../parser/spec#FR-PARSE-010|FR-PARSE-010]] Attribute merging (should)
- [[../parser/spec#FR-PARSE-011|FR-PARSE-011]] Text coalescing (must)
- [[../parser/spec#FR-PARSE-012|FR-PARSE-012]] Blank text dropped by default (must)
- [[../parser/spec#FR-PARSE-013|FR-PARSE-013]] Whitespace preserved on request (must)
- [[../parser/spec#FR-PARSE-014|FR-PARSE-014]] Whitespace inside a text run survives chunking (must)
- [[../parser/spec#FR-PARSE-015|FR-PARSE-015]] Maximum nesting depth (must)
- [[../parser/spec#FR-PARSE-016|FR-PARSE-016]] Depth recalculation on restructuring (must)
- [[../parser/spec#FR-PARSE-017|FR-PARSE-017]] Depth limit cannot be bypassed (must)
- [[../parser/spec#FR-PARSE-018|FR-PARSE-018]] Zero depth limit (should)
- [[../parser/spec#FR-PARSE-019|FR-PARSE-019]] Strict mode (must)
- [[../parser/spec#FR-PARSE-020|FR-PARSE-020]] Recovery in non-strict mode (must)
- [[../parser/spec#FR-PARSE-021|FR-PARSE-021]] Comment handling (must)
- [[../parser/spec#FR-PARSE-022|FR-PARSE-022]] Comments outside the root element (must)
- [[../parser/spec#FR-PARSE-023|FR-PARSE-023]] Text independent of comment setting (must)
- [[../parser/spec#FR-PARSE-024|FR-PARSE-024]] Unrepresented constructs (should)
- [[../parser/spec#FR-PARSE-025|FR-PARSE-025]] Template contents (must)
- [[../parser/spec#FR-PARSE-026|FR-PARSE-026]] Root selection (must)
- [[../parser/spec#FR-PARSE-027|FR-PARSE-027]] Fragment parsing (must)
- [[../parser/spec#FR-PARSE-028|FR-PARSE-028]] Fragment root normalisation (must)
- [[../parser/spec#FR-PARSE-029|FR-PARSE-029]] Fragment content filtering and empty result (must)
- [[../parser/spec#FR-PARSE-030|FR-PARSE-030]] Fragment and document share the depth budget (must)
- [[../parser/spec#FR-PARSE-031|FR-PARSE-031]] Parse error type (must)
- [[../parser/spec#FR-PARSE-032|FR-PARSE-032]] Error position accessors (could)
- [[../parser/spec#FR-PARSE-033|FR-PARSE-033]] Error wrapping (must)
- [[../parser/spec#FR-PARSE-034|FR-PARSE-034]] Source location types (could)
- [[../parser/spec#FR-PARSE-035|FR-PARSE-035]] MathML integration points (should)
- [[../parser/spec#FR-PARSE-036|FR-PARSE-036]] Linear-time text accumulation (should)
- [[../parser/spec#FR-PARSE-037|FR-PARSE-037]] UTF-8 input only (should)
- [[../parser/spec#FR-PARSE-038|FR-PARSE-038]] XML parsing (must)
- [[../parser/spec#FR-PARSE-039|FR-PARSE-039]] XML recovery and strict mode (must)
- [[../parser/spec#FR-PARSE-040|FR-PARSE-040]] selectedcontent (must)
- [[../parser/spec#FR-PARSE-041|FR-PARSE-041]] Attributes per tag (must)
- [[../parser/spec#FR-PARSE-042|FR-PARSE-042]] Node budget (must)
- [[../parser/spec#FR-PARSE-043|FR-PARSE-043]] Stop at a passed limit (must)
- [[../parser/spec#FR-PARSE-044|FR-PARSE-044]] Parse time and distinct names (must)
- [[../parser/spec#FR-PARSE-045|FR-PARSE-045]] Byte order mark (must)

### query

- [[../query/spec#FR-QRY-001|FR-QRY-001]] Compile a selector string (must)
- [[../query/spec#FR-QRY-002|FR-QRY-002]] Report invalid selectors as a typed error (must)
- [[../query/spec#FR-QRY-003|FR-QRY-003]] Expose the original selector text and be cloneable (must)
- [[../query/spec#FR-QRY-004|FR-QRY-004]] Supported selector grammar (must)
- [[../query/spec#FR-QRY-005|FR-QRY-005]] `:link` and `:any-link` (should)
- [[../query/spec#FR-QRY-006|FR-QRY-006]] Reject unsupported extensions (must)
- [[../query/spec#FR-QRY-007|FR-QRY-007]] Type names match case-insensitively (must)
- [[../query/spec#FR-QRY-008|FR-QRY-008]] Attribute names case-insensitive, values per operator (must)
- [[../query/spec#FR-QRY-009|FR-QRY-009]] Class and ID matching is case-sensitive (must)
- [[../query/spec#FR-QRY-010|FR-QRY-010]] Namespaces are ignored (could)
- [[../query/spec#FR-QRY-011|FR-QRY-011]] `:empty` ignores whitespace and comments (must)
- [[../query/spec#FR-QRY-012|FR-QRY-012]] `:root` (should)
- [[../query/spec#FR-QRY-013|FR-QRY-013]] `find` returns the first match in document order (must)
- [[../query/spec#FR-QRY-014|FR-QRY-014]] `find_all` returns all matches in document order (must)
- [[../query/spec#FR-QRY-015|FR-QRY-015]] Indexed fast path for plain `#id` and `.class` (must)
- [[../query/spec#FR-QRY-016|FR-QRY-016]] Fast path equals the full matcher (must)
- [[../query/spec#FR-QRY-017|FR-QRY-017]] Non-plain identifiers fall back to full parsing (must)
- [[../query/spec#FR-QRY-018|FR-QRY-018]] Scoped search covers descendants only (must)
- [[../query/spec#FR-QRY-019|FR-QRY-019]] Scoped matching sees the whole document (should)
- [[../query/spec#FR-QRY-020|FR-QRY-020]] Compiled-selector search (must)
- [[../query/spec#FR-QRY-021|FR-QRY-021]] Per-search selector caches (should)
- [[../query/spec#FR-QRY-022|FR-QRY-022]] Extract text by selector (must)
- [[../query/spec#FR-QRY-023|FR-QRY-023]] Extract attributes by selector (must)
- [[../query/spec#FR-QRY-024|FR-QRY-024]] Extraction propagates selector errors (must)
- [[../query/spec#FR-QRY-025|FR-QRY-025]] `Filter` builder (must)
- [[../query/spec#FR-QRY-026|FR-QRY-026]] `Filter::matches` semantics (must)
- [[../query/spec#FR-QRY-027|FR-QRY-027]] `Filter::is_empty` (should)
- [[../query/spec#FR-QRY-028|FR-QRY-028]] Filter search (must)
- [[../query/spec#FR-QRY-029|FR-QRY-029]] Selector explanation (must)
- [[../query/spec#FR-QRY-030|FR-QRY-030]] Specificity computation (should)
- [[../query/spec#FR-QRY-031|FR-QRY-031]] `Specificity` value type (should)
- [[../query/spec#FR-QRY-032|FR-QRY-032]] Human-readable description (could)
- [[../query/spec#FR-QRY-033|FR-QRY-033]] Performance hints (could)
- [[../query/spec#FR-QRY-034|FR-QRY-034]] Explanation formatting (could)
- [[../query/spec#FR-QRY-035|FR-QRY-035]] Text node iterator (must)
- [[../query/spec#FR-QRY-036|FR-QRY-036]] `QueryError` API (must)
- [[../query/spec#FR-QRY-037|FR-QRY-037]] Result alias and "not found" distinction (must)
- [[../query/spec#FR-QRY-038|FR-QRY-038]] Public surface of `query` (must)
- [[../query/spec#FR-QRY-039|FR-QRY-039]] Test one element against a selector (must)
- [[../query/spec#FR-QRY-040|FR-QRY-040]] Relational and list pseudo-classes (must)
- [[../query/spec#FR-QRY-041|FR-QRY-041]] Form-state pseudo-classes (must)
- [[../query/spec#FR-QRY-042|FR-QRY-042]] Language pseudo-class (must)
- [[../query/spec#FR-QRY-043|FR-QRY-043]] Text-containment pseudo-class (must)
- [[../query/spec#FR-QRY-044|FR-QRY-044]] Tree dependence of a compiled selector (must)
- [[../query/spec#FR-QRY-045|FR-QRY-045]] Selectors on XML documents (must)
- [[../query/spec#FR-QRY-046|FR-QRY-046]] Matching time of combinators and counting pseudo-classes (must)
- [[../query/spec#FR-QRY-047|FR-QRY-047]] Combinator limit (must)

### soup-api

- [[../soup-api/spec#FR-SOUP-001|FR-SOUP-001]] Lenient parse (must)
- [[../soup-api/spec#FR-SOUP-002|FR-SOUP-002]] Configured parse returns a result (must)
- [[../soup-api/spec#FR-SOUP-003|FR-SOUP-003]] `SoupConfig` defaults and shape (must)
- [[../soup-api/spec#FR-SOUP-004|FR-SOUP-004]] Builder (must)
- [[../soup-api/spec#FR-SOUP-005|FR-SOUP-005]] Depth limit (must)
- [[../soup-api/spec#FR-SOUP-006|FR-SOUP-006]] Strict mode (should)
- [[../soup-api/spec#FR-SOUP-007|FR-SOUP-007]] Whitespace handling (must)
- [[../soup-api/spec#FR-SOUP-008|FR-SOUP-008]] Comments (must)
- [[../soup-api/spec#FR-SOUP-009|FR-SOUP-009]] Parse from file (should)
- [[../soup-api/spec#FR-SOUP-010|FR-SOUP-010]] Fragment parsing (must)
- [[../soup-api/spec#FR-SOUP-011|FR-SOUP-011]] Configured fragment parsing (must)
- [[../soup-api/spec#FR-SOUP-012|FR-SOUP-012]] Fragment root is finalized and parentless (must)
- [[../soup-api/spec#FR-SOUP-013|FR-SOUP-013]] `<template>` contents (must)
- [[../soup-api/spec#FR-SOUP-014|FR-SOUP-014]] Soup query methods (must)
- [[../soup-api/spec#FR-SOUP-015|FR-SOUP-015]] Compiled queries on Soup (must)
- [[../soup-api/spec#FR-SOUP-016|FR-SOUP-016]] Soup extraction helpers (should)
- [[../soup-api/spec#FR-SOUP-017|FR-SOUP-017]] Document accessors (must)
- [[../soup-api/spec#FR-SOUP-018|FR-SOUP-018]] Title (should)
- [[../soup-api/spec#FR-SOUP-019|FR-SOUP-019]] Document text (must)
- [[../soup-api/spec#FR-SOUP-020|FR-SOUP-020]] Document serialization (must)
- [[../soup-api/spec#FR-SOUP-021|FR-SOUP-021]] Node-count preallocation (could)
- [[../soup-api/spec#FR-SOUP-022|FR-SOUP-022]] `Tag` handle is total (must)
- [[../soup-api/spec#FR-SOUP-023|FR-SOUP-023]] Tag identity and copying (must)
- [[../soup-api/spec#FR-SOUP-024|FR-SOUP-024]] Name and attributes (must)
- [[../soup-api/spec#FR-SOUP-025|FR-SOUP-025]] Classes (must)
- [[../soup-api/spec#FR-SOUP-026|FR-SOUP-026]] Text extraction (must)
- [[../soup-api/spec#FR-SOUP-027|FR-SOUP-027]] HTML serialization (must)
- [[../soup-api/spec#FR-SOUP-028|FR-SOUP-028]] Parent and ancestors (must)
- [[../soup-api/spec#FR-SOUP-029|FR-SOUP-029]] Children and descendants (must)
- [[../soup-api/spec#FR-SOUP-030|FR-SOUP-030]] Siblings (must)
- [[../soup-api/spec#FR-SOUP-031|FR-SOUP-031]] `closest` (must)
- [[../soup-api/spec#FR-SOUP-032|FR-SOUP-032]] Scoped queries on Tag (must)
- [[../soup-api/spec#FR-SOUP-033|FR-SOUP-033]] Text nodes (should)
- [[../soup-api/spec#FR-SOUP-034|FR-SOUP-034]] Direct-child filters (should)
- [[../soup-api/spec#FR-SOUP-035|FR-SOUP-035]] Serialization functions (must)
- [[../soup-api/spec#FR-SOUP-036|FR-SOUP-036]] `HtmlSerializer` trait (should)
- [[../soup-api/spec#FR-SOUP-037|FR-SOUP-037]] Escaping utilities (must)
- [[../soup-api/spec#FR-SOUP-038|FR-SOUP-038]] Void elements (must)
- [[../soup-api/spec#FR-SOUP-039|FR-SOUP-039]] Error enum (must)
- [[../soup-api/spec#FR-SOUP-040|FR-SOUP-040]] Error constructors (should)
- [[../soup-api/spec#FR-SOUP-041|FR-SOUP-041]] Source positions (should)
- [[../soup-api/spec#FR-SOUP-042|FR-SOUP-042]] Public export surface (must)
- [[../soup-api/spec#FR-SOUP-043|FR-SOUP-043]] Shared cross-binding fixtures (must)
- [[../soup-api/spec#FR-SOUP-044|FR-SOUP-044]] Text with options (must)
- [[../soup-api/spec#FR-SOUP-045|FR-SOUP-045]] Byte input with encoding detection (must)
- [[../soup-api/spec#FR-SOUP-046|FR-SOUP-046]] Fragment from bytes (must)

### streaming

- [[../streaming/spec#FR-STRM-001|FR-STRM-001]] Default construction (must)
- [[../streaming/spec#FR-STRM-002|FR-STRM-002]] Configured construction (must)
- [[../streaming/spec#FR-STRM-003|FR-STRM-003]] Config builder (must)
- [[../streaming/spec#FR-STRM-004|FR-STRM-004]] Preallocation clamp (must)
- [[../streaming/spec#FR-STRM-005|FR-STRM-005]] Strict mode passthrough (should)
- [[../streaming/spec#FR-STRM-006|FR-STRM-006]] Element handler registration (must)
- [[../streaming/spec#FR-STRM-007|FR-STRM-007]] Invalid selector rejection (must)
- [[../streaming/spec#FR-STRM-008|FR-STRM-008]] Text handler (must)
- [[../streaming/spec#FR-STRM-009|FR-STRM-009]] End-tag handler (must)
- [[../streaming/spec#FR-STRM-010|FR-STRM-010]] Chunk-boundary independence (must)
- [[../streaming/spec#FR-STRM-011|FR-STRM-011]] Output sink (must)
- [[../streaming/spec#FR-STRM-012|FR-STRM-012]] Handler error propagation (must)
- [[../streaming/spec#FR-STRM-013|FR-STRM-013]] Failed stream is poisoned (must)
- [[../streaming/spec#FR-STRM-014|FR-STRM-014]] End transition (must)
- [[../streaming/spec#FR-STRM-015|FR-STRM-015]] Batched writes (should)
- [[../streaming/spec#FR-STRM-016|FR-STRM-016]] Byte statistics (must)
- [[../streaming/spec#FR-STRM-017|FR-STRM-017]] Element statistics (must)
- [[../streaming/spec#FR-STRM-018|FR-STRM-018]] Text-node statistics (should)
- [[../streaming/spec#FR-STRM-019|FR-STRM-019]] Element read API (must)
- [[../streaming/spec#FR-STRM-020|FR-STRM-020]] Attribute mutation (must)
- [[../streaming/spec#FR-STRM-021|FR-STRM-021]] Content mutation with escaping (must)
- [[../streaming/spec#FR-STRM-022|FR-STRM-022]] Removal (should)
- [[../streaming/spec#FR-STRM-023|FR-STRM-023]] Typestate lifecycle (must)
- [[../streaming/spec#FR-STRM-024|FR-STRM-024]] Thread transfer (should)
- [[../streaming/spec#FR-STRM-025|FR-STRM-025]] Charset adjustment (could)
- [[../streaming/spec#FR-STRM-026|FR-STRM-026]] Feature gating and error variants (must)
- [[../streaming/spec#FR-STRM-027|FR-STRM-027]] Memory limit (must)
- [[../streaming/spec#FR-STRM-028|FR-STRM-028]] Detached element (must)
- [[../streaming/spec#FR-STRM-029|FR-STRM-029]] Stream slot (must)
- [[../streaming/spec#FR-STRM-030|FR-STRM-030]] Input encoding (must)
- [[../streaming/spec#FR-STRM-031|FR-STRM-031]] Pass-through at the memory limit (must)
- [[../streaming/spec#FR-STRM-032|FR-STRM-032]] Document handlers (must)
- [[../streaming/spec#FR-STRM-033|FR-STRM-033]] Selectors that depend on the tree (must)
- [[../streaming/spec#FR-STRM-034|FR-STRM-034]] Decoded attribute values in selectors (must)
- [[../streaming/spec#FR-STRM-035|FR-STRM-035]] Pass-through handler (must)
- [[../streaming/spec#FR-STRM-036|FR-STRM-036]] End tag view (must)
- [[../streaming/spec#FR-STRM-037|FR-STRM-037]] Elements without an end tag (must)

### parallel

- [[../parallel/spec#FR-PAR-001|FR-PAR-001]] One batch function (must)
- [[../parallel/spec#FR-PAR-002|FR-PAR-002]] Order preservation (must)
- [[../parallel/spec#FR-PAR-003|FR-PAR-003]] Empty and single batches (must)
- [[../parallel/spec#FR-PAR-004|FR-PAR-004]] Configured batch with per-document results (must)
- [[../parallel/spec#FR-PAR-007|FR-PAR-007]] Malformed and empty documents do not abort the batch (must)
- [[../parallel/spec#FR-PAR-008|FR-PAR-008]] Thread safety and concurrent callers (must)
- [[../parallel/spec#FR-PAR-009|FR-PAR-009]] Large-input handling (should)
- [[../parallel/spec#FR-PAR-010|FR-PAR-010]] Tracing span (could)
- [[../parallel/spec#FR-PAR-011|FR-PAR-011]] Feature gating and re-export (must)
- [[../parallel/spec#FR-PAR-012|FR-PAR-012]] Binding consumers surface per-document errors (should)
- [[../parallel/spec#FR-PAR-013|FR-PAR-013]] Batch of bytes (must)

### cli

- [[../cli/spec#FR-CLI-001|FR-CLI-001]] Positional selector and files (must)
- [[../cli/spec#FR-CLI-002|FR-CLI-002]] Named selectors shift positionals into files (must)
- [[../cli/spec#FR-CLI-003|FR-CLI-003]] Named selector syntax (must)
- [[../cli/spec#FR-CLI-004|FR-CLI-004]] Selector required (must)
- [[../cli/spec#FR-CLI-005|FR-CLI-005]] CSV requires named selectors (must)
- [[../cli/spec#FR-CLI-006|FR-CLI-006]] Interactive and explain modes skip selector validation (must)
- [[../cli/spec#FR-CLI-007|FR-CLI-007]] `--url` excludes files (must)
- [[../cli/spec#FR-CLI-008|FR-CLI-008]] Timeout bounds (must)
- [[../cli/spec#FR-CLI-009|FR-CLI-009]] Filename prefix rule (must)
- [[../cli/spec#FR-CLI-010|FR-CLI-010]] Clap-generated surface (should)
- [[../cli/spec#FR-CLI-011|FR-CLI-011]] Selector compiled once before any input (must)
- [[../cli/spec#FR-CLI-012|FR-CLI-012]] Text or attribute value (must)
- [[../cli/spec#FR-CLI-013|FR-CLI-013]] First match only (must)
- [[../cli/spec#FR-CLI-014|FR-CLI-014]] Capture level follows the output format (must)
- [[../cli/spec#FR-CLI-015|FR-CLI-015]] Parser limits surface as run errors (must)
- [[../cli/spec#FR-CLI-016|FR-CLI-016]] Emptiness of results (must)
- [[../cli/spec#FR-CLI-017|FR-CLI-017]] Stdin input (must)
- [[../cli/spec#FR-CLI-018|FR-CLI-018]] Parallel file processing with stable order (must)
- [[../cli/spec#FR-CLI-019|FR-CLI-019]] Thread count (should)
- [[../cli/spec#FR-CLI-020|FR-CLI-020]] Per-file failure isolation (must)
- [[../cli/spec#FR-CLI-021|FR-CLI-021]] Empty results in file mode (should)
- [[../cli/spec#FR-CLI-022|FR-CLI-022]] Text output (must)
- [[../cli/spec#FR-CLI-023|FR-CLI-023]] Text output for named selectors (must)
- [[../cli/spec#FR-CLI-024|FR-CLI-024]] Colour (should)
- [[../cli/spec#FR-CLI-025|FR-CLI-025]] NUL delimiter (must)
- [[../cli/spec#FR-CLI-026|FR-CLI-026]] JSON output (must)
- [[../cli/spec#FR-CLI-027|FR-CLI-027]] Pretty JSON (should)
- [[../cli/spec#FR-CLI-028|FR-CLI-028]] HTML output (must)
- [[../cli/spec#FR-CLI-029|FR-CLI-029]] CSV output (single) (could)
- [[../cli/spec#FR-CLI-030|FR-CLI-030]] CSV output (named) (must)
- [[../cli/spec#FR-CLI-031|FR-CLI-031]] Closed stdout is a normal end (must)
- [[../cli/spec#FR-CLI-032|FR-CLI-032]] Exit codes (must)
- [[../cli/spec#FR-CLI-033|FR-CLI-033]] Quiet mode (must)
- [[../cli/spec#FR-CLI-034|FR-CLI-034]] Explain mode (must)
- [[../cli/spec#FR-CLI-035|FR-CLI-035]] Diagnostics through RUST_LOG (should)
- [[../cli/spec#FR-CLI-036|FR-CLI-036]] URL validation (must)
- [[../cli/spec#FR-CLI-037|FR-CLI-037]] Plain GET with user agent (must)
- [[../cli/spec#FR-CLI-038|FR-CLI-038]] HTTP status (must)
- [[../cli/spec#FR-CLI-039|FR-CLI-039]] Global deadline (must)
- [[../cli/spec#FR-CLI-040|FR-CLI-040]] Response size cap and page decoding (must)
- [[../cli/spec#FR-CLI-041|FR-CLI-041]] HTTPS stays on HTTPS (must)
- [[../cli/spec#FR-CLI-042|FR-CLI-042]] No URL material in messages or logs (must)
- [[../cli/spec#FR-CLI-053|FR-CLI-053]] Unusable proxies are refused (must)
- [[../cli/spec#FR-CLI-043|FR-CLI-043]] Session loop (must)
- [[../cli/spec#FR-CLI-044|FR-CLI-044]] REPL exit status (must)
- [[../cli/spec#FR-CLI-045|FR-CLI-045]] `:load` (must)
- [[../cli/spec#FR-CLI-046|FR-CLI-046]] Failed parse keeps the document (must)
- [[../cli/spec#FR-CLI-047|FR-CLI-047]] `:url` (must)
- [[../cli/spec#FR-CLI-048|FR-CLI-048]] Selector query in the REPL (must)
- [[../cli/spec#FR-CLI-049|FR-CLI-049]] `:count`, `:explain`, `:history` (should)
- [[../cli/spec#FR-CLI-050|FR-CLI-050]] `:tree` (should)
- [[../cli/spec#FR-CLI-051|FR-CLI-051]] `:help` and unknown commands (must)
- [[../cli/spec#FR-CLI-052|FR-CLI-052]] Feature `url` (must)
- [[../cli/spec#FR-CLI-054|FR-CLI-054]] Text separator and stripping (must)
- [[../cli/spec#FR-CLI-055|FR-CLI-055]] Input encoding (must)
- [[../cli/spec#FR-CLI-056|FR-CLI-056]] Streaming mode (must)
- [[../cli/spec#FR-CLI-057|FR-CLI-057]] Streaming mode failures and closed output (must)
- [[../cli/spec#FR-CLI-058|FR-CLI-058]] XML input (must)
- [[../cli/spec#FR-CLI-059|FR-CLI-059]] Line editing in interactive mode (should)
- [[../cli/spec#FR-CLI-060|FR-CLI-060]] Control characters on a terminal (must)
- [[../cli/spec#FR-CLI-061|FR-CLI-061]] Bounded output memory (must)

### bindings-python

- [[../bindings-python/spec#FR-PY-001|FR-PY-001]] Module layout and exports (must)
- [[../bindings-python/spec#FR-PY-002|FR-PY-002]] SoupConfig construction and mutation (must)
- [[../bindings-python/spec#FR-PY-003|FR-PY-003]] Config passthrough to core (must)
- [[../bindings-python/spec#FR-PY-004|FR-PY-004]] Soup constructor (must)
- [[../bindings-python/spec#FR-PY-005|FR-PY-005]] Blank input yields an empty document (must)
- [[../bindings-python/spec#FR-PY-006|FR-PY-006]] Parse from file (must)
- [[../bindings-python/spec#FR-PY-007|FR-PY-007]] Fragment parsing (must)
- [[../bindings-python/spec#FR-PY-008|FR-PY-008]] Document queries (must)
- [[../bindings-python/spec#FR-PY-009|FR-PY-009]] Invalid selector error (must)
- [[../bindings-python/spec#FR-PY-010|FR-PY-010]] Compiled selectors (must)
- [[../bindings-python/spec#FR-PY-011|FR-PY-011]] Compiled selector matching (must)
- [[../bindings-python/spec#FR-PY-012|FR-PY-012]] Bulk extraction (must)
- [[../bindings-python/spec#FR-PY-013|FR-PY-013]] Soup properties and serialization (must)
- [[../bindings-python/spec#FR-PY-014|FR-PY-014]] Tag content properties (must)
- [[../bindings-python/spec#FR-PY-015|FR-PY-015]] Tag attributes and classes (must)
- [[../bindings-python/spec#FR-PY-016|FR-PY-016]] Basic navigation properties (must)
- [[../bindings-python/spec#FR-PY-017|FR-PY-017]] Ancestors and closest (must)
- [[../bindings-python/spec#FR-PY-018|FR-PY-018]] Sibling collections (must)
- [[../bindings-python/spec#FR-PY-019|FR-PY-019]] Scoped queries (must)
- [[../bindings-python/spec#FR-PY-020|FR-PY-020]] text_nodes (must)
- [[../bindings-python/spec#FR-PY-021|FR-PY-021]] Filtered children (must)
- [[../bindings-python/spec#FR-PY-022|FR-PY-022]] Python data-model protocol on Tag (must)
- [[../bindings-python/spec#FR-PY-023|FR-PY-023]] Thread-safe child iterator (must)
- [[../bindings-python/spec#FR-PY-024|FR-PY-024]] Tags keep their document alive (must)
- [[../bindings-python/spec#FR-PY-025|FR-PY-025]] parse_batch (must)
- [[../bindings-python/spec#FR-PY-026|FR-PY-026]] parse_batch errors (must)
- [[../bindings-python/spec#FR-PY-027|FR-PY-027]] Type stubs (must)
- [[../bindings-python/spec#FR-PY-028|FR-PY-028]] Shared cross-binding cases (should)
- [[../bindings-python/spec#FR-PY-029|FR-PY-029]] Free-threaded module declaration (must)
- [[../bindings-python/spec#FR-PY-030|FR-PY-030]] Packaging (must)
- [[../bindings-python/spec#FR-PY-031|FR-PY-031]] Text options (must)
- [[../bindings-python/spec#FR-PY-032|FR-PY-032]] Byte input (must)
- [[../bindings-python/spec#FR-PY-033|FR-PY-033]] Streaming rewriter (must)
- [[../bindings-python/spec#FR-PY-034|FR-PY-034]] XML and byte input (must)
- [[../bindings-python/spec#FR-PY-035|FR-PY-035]] Streaming options and document handlers (must)

### bindings-node

- [[../bindings-node/spec#FR-NODE-001|FR-NODE-001]] Package entry and exports (must)
- [[../bindings-node/spec#FR-NODE-002|FR-NODE-002]] Platform loader and binary packages (must)
- [[../bindings-node/spec#FR-NODE-003|FR-NODE-003]] SoupConfig as options object (must)
- [[../bindings-node/spec#FR-NODE-004|FR-NODE-004]] Soup constructor (must)
- [[../bindings-node/spec#FR-NODE-005|FR-NODE-005]] Blank input (must)
- [[../bindings-node/spec#FR-NODE-006|FR-NODE-006]] fromFile (must)
- [[../bindings-node/spec#FR-NODE-007|FR-NODE-007]] parseFragment (must)
- [[../bindings-node/spec#FR-NODE-008|FR-NODE-008]] Document queries (must)
- [[../bindings-node/spec#FR-NODE-009|FR-NODE-009]] Selector error mapping (must)
- [[../bindings-node/spec#FR-NODE-010|FR-NODE-010]] CompiledSelector (must)
- [[../bindings-node/spec#FR-NODE-011|FR-NODE-011]] Bulk extraction (must)
- [[../bindings-node/spec#FR-NODE-012|FR-NODE-012]] Soup getters (must)
- [[../bindings-node/spec#FR-NODE-013|FR-NODE-013]] Tag content getters (must)
- [[../bindings-node/spec#FR-NODE-014|FR-NODE-014]] Attributes and classes (must)
- [[../bindings-node/spec#FR-NODE-015|FR-NODE-015]] Navigation getters (must)
- [[../bindings-node/spec#FR-NODE-016|FR-NODE-016]] Ancestors and closest (must)
- [[../bindings-node/spec#FR-NODE-017|FR-NODE-017]] Sibling collections (must)
- [[../bindings-node/spec#FR-NODE-018|FR-NODE-018]] Scoped queries and child count (must)
- [[../bindings-node/spec#FR-NODE-019|FR-NODE-019]] textNodes, childrenByName, childrenByClass (must)
- [[../bindings-node/spec#FR-NODE-020|FR-NODE-020]] parseBatch (must)
- [[../bindings-node/spec#FR-NODE-021|FR-NODE-021]] version() (should)
- [[../bindings-node/spec#FR-NODE-022|FR-NODE-022]] Generated declarations are committed and current (must)
- [[../bindings-node/spec#FR-NODE-023|FR-NODE-023]] Shared cross-binding cases (should)
- [[../bindings-node/spec#FR-NODE-024|FR-NODE-024]] Test runner guards against empty runs (should)
- [[../bindings-node/spec#FR-NODE-025|FR-NODE-025]] Text options (must)
- [[../bindings-node/spec#FR-NODE-026|FR-NODE-026]] Byte input (must)
- [[../bindings-node/spec#FR-NODE-027|FR-NODE-027]] Streaming rewriter (must)
- [[../bindings-node/spec#FR-NODE-028|FR-NODE-028]] Asynchronous parsing (must)
- [[../bindings-node/spec#FR-NODE-029|FR-NODE-029]] XML and byte input (must)
- [[../bindings-node/spec#FR-NODE-030|FR-NODE-030]] Constructors require new (must)

### bindings-wasm

- [[../bindings-wasm/spec#FR-WASM-001|FR-WASM-001]] Module initialization (must)
- [[../bindings-wasm/spec#FR-WASM-002|FR-WASM-002]] SoupConfig class (must)
- [[../bindings-wasm/spec#FR-WASM-003|FR-WASM-003]] Soup constructor (must)
- [[../bindings-wasm/spec#FR-WASM-004|FR-WASM-004]] Blank input (must)
- [[../bindings-wasm/spec#FR-WASM-005|FR-WASM-005]] parseFragment (must)
- [[../bindings-wasm/spec#FR-WASM-006|FR-WASM-006]] Document queries (must)
- [[../bindings-wasm/spec#FR-WASM-007|FR-WASM-007]] Error messages (should)
- [[../bindings-wasm/spec#FR-WASM-008|FR-WASM-008]] CompiledSelector (must)
- [[../bindings-wasm/spec#FR-WASM-009|FR-WASM-009]] Bulk extraction (must)
- [[../bindings-wasm/spec#FR-WASM-010|FR-WASM-010]] Soup getters (must)
- [[../bindings-wasm/spec#FR-WASM-011|FR-WASM-011]] Tag content getters (must)
- [[../bindings-wasm/spec#FR-WASM-012|FR-WASM-012]] Attributes and classes (must)
- [[../bindings-wasm/spec#FR-WASM-013|FR-WASM-013]] Navigation getters (must)
- [[../bindings-wasm/spec#FR-WASM-014|FR-WASM-014]] Ancestors and closest (must)
- [[../bindings-wasm/spec#FR-WASM-015|FR-WASM-015]] Sibling collections (must)
- [[../bindings-wasm/spec#FR-WASM-016|FR-WASM-016]] Scoped queries and child count (must)
- [[../bindings-wasm/spec#FR-WASM-017|FR-WASM-017]] textNodes and filtered children (must)
- [[../bindings-wasm/spec#FR-WASM-018|FR-WASM-018]] parseBatch (sequential) (must)
- [[../bindings-wasm/spec#FR-WASM-019|FR-WASM-019]] version() (should)
- [[../bindings-wasm/spec#FR-WASM-020|FR-WASM-020]] Type declarations (must)
- [[../bindings-wasm/spec#FR-WASM-021|FR-WASM-021]] Shared cross-binding cases (should)
- [[../bindings-wasm/spec#FR-WASM-022|FR-WASM-022]] Build profile (should)
- [[../bindings-wasm/spec#FR-WASM-023|FR-WASM-023]] Package format (must)
- [[../bindings-wasm/spec#FR-WASM-024|FR-WASM-024]] Text options (must)
- [[../bindings-wasm/spec#FR-WASM-025|FR-WASM-025]] Byte input (must)
- [[../bindings-wasm/spec#FR-WASM-026|FR-WASM-026]] Streaming rewriter (must)
- [[../bindings-wasm/spec#FR-WASM-027|FR-WASM-027]] XML and byte input (must)

### build-ci

- [[../build-ci/spec#FR-CI-001|FR-CI-001]] Change detection (must)
- [[../build-ci/spec#FR-CI-002|FR-CI-002]] Path filter definitions (must)
- [[../build-ci/spec#FR-CI-003|FR-CI-003]] Formatting gate (must)
- [[../build-ci/spec#FR-CI-004|FR-CI-004]] Clippy with default features (must)
- [[../build-ci/spec#FR-CI-005|FR-CI-005]] Clippy with all features and rustdoc gate (must)
- [[../build-ci/spec#FR-CI-006|FR-CI-006]] Dependency audit (must)
- [[../build-ci/spec#FR-CI-007|FR-CI-007]] MSRV verification (must)
- [[../build-ci/spec#FR-CI-008|FR-CI-008]] Rust tests, default features (must)
- [[../build-ci/spec#FR-CI-009|FR-CI-009]] Rust tests, all features (must)
- [[../build-ci/spec#FR-CI-010|FR-CI-010]] Python matrix (must)
- [[../build-ci/spec#FR-CI-011|FR-CI-011]] Free-threaded Python leg (should)
- [[../build-ci/spec#FR-CI-012|FR-CI-012]] Node.js matrix and generated-file drift check (must)
- [[../build-ci/spec#FR-CI-013|FR-CI-013]] WASM matrix (must)
- [[../build-ci/spec#FR-CI-014|FR-CI-014]] Coverage upload (should)
- [[../build-ci/spec#FR-CI-015|FR-CI-015]] Non-blocking semver check (should)
- [[../build-ci/spec#FR-CI-016|FR-CI-016]] Aggregate gate (must)
- [[../build-ci/spec#FR-CI-017|FR-CI-017]] Concurrency and least privilege (must)
- [[../build-ci/spec#FR-CI-018|FR-CI-018]] Pinned actions (must)
- [[../build-ci/spec#FR-CI-019|FR-CI-019]] Locked tool installation through mise (must)
- [[../build-ci/spec#FR-CI-020|FR-CI-020]] Task catalog is the CI contract (must)
- [[../build-ci/spec#FR-CI-021|FR-CI-021]] Per-environment tool overrides (should)
- [[../build-ci/spec#FR-CI-022|FR-CI-022]] Dependabot schedule (should)
- [[../build-ci/spec#FR-CI-023|FR-CI-023]] Dependabot auto-merge (should)
- [[../build-ci/spec#FR-CI-024|FR-CI-024]] PR labeler (could)
- [[../build-ci/spec#FR-CI-025|FR-CI-025]] Dependency policy (must)
- [[../build-ci/spec#FR-CI-026|FR-CI-026]] Compiler and lint baseline (must)
- [[../build-ci/spec#FR-CI-027|FR-CI-027]] Documentation workflow (should)
- [[../build-ci/spec#FR-CI-028|FR-CI-028]] Codecov configuration (could)
- [[../build-ci/spec#FR-CI-029|FR-CI-029]] Fuzz targets (could)
- [[../build-ci/spec#FR-CI-034|FR-CI-034]] Workflow audit (should)
- [[../build-ci/spec#FR-CI-035|FR-CI-035]] Tool pin report (could)
- [[../build-ci/spec#FR-CI-030|FR-CI-030]] Benchmarks (should)
- [[../build-ci/spec#FR-CI-031|FR-CI-031]] Cross-binding shared test cases (should)
- [[../build-ci/spec#FR-CI-032|FR-CI-032]] Line-ending normalization (could)
- [[../build-ci/spec#FR-CI-033|FR-CI-033]] Contribution templates (could)
- [[../build-ci/spec#FR-CI-036|FR-CI-036]] Node platform build job (must)
- [[../build-ci/spec#FR-CI-037|FR-CI-037]] Shared input and output cases (must)
- [[../build-ci/spec#FR-CI-038|FR-CI-038]] CLI without the url feature (must)

### release

- [[../release/spec#FR-REL-001|FR-REL-001]] Tag trigger (must)
- [[../release/spec#FR-REL-002|FR-REL-002]] Tag and manifest agreement (must)
- [[../release/spec#FR-REL-003|FR-REL-003]] crates.io publication through OIDC (must)
- [[../release/spec#FR-REL-004|FR-REL-004]] CLI binaries for five platforms (must)
- [[../release/spec#FR-REL-005|FR-REL-005]] Python wheels, two stable ABIs per platform (must)
- [[../release/spec#FR-REL-006|FR-REL-006]] Python sdist (must)
- [[../release/spec#FR-REL-007|FR-REL-007]] PyPI trusted publishing (must)
- [[../release/spec#FR-REL-026|FR-REL-026]] Release file check (must)
- [[../release/spec#FR-REL-008|FR-REL-008]] Node.js native builds for six platforms (must)
- [[../release/spec#FR-REL-009|FR-REL-009]] npm platform-package consistency (must)
- [[../release/spec#FR-REL-010|FR-REL-010]] Package verification before publishing (must)
- [[../release/spec#FR-REL-011|FR-REL-011]] Idempotent ordered npm publication (must)
- [[../release/spec#FR-REL-012|FR-REL-012]] WASM package publication (must)
- [[../release/spec#FR-REL-013|FR-REL-013]] GitHub Release (must)
- [[../release/spec#FR-REL-014|FR-REL-014]] Aggregated result (should)
- [[../release/spec#FR-REL-015|FR-REL-015]] Pinned release tooling (should)
- [[../release/spec#FR-REL-016|FR-REL-016]] Version bump script (must)
- [[../release/spec#FR-REL-017|FR-REL-017]] Manifests touched by the bump (must)
- [[../release/spec#FR-REL-018|FR-REL-018]] Lock file refresh (should)
- [[../release/spec#FR-REL-019|FR-REL-019]] Changelog discipline (must)
- [[../release/spec#FR-REL-020|FR-REL-020]] Conventional commits and PR titles (should)
- [[../release/spec#FR-REL-021|FR-REL-021]] MSRV is a single declared value (must)
- [[../release/spec#FR-REL-022|FR-REL-022]] Documentation deploy as part of release surface (should)
- [[../release/spec#FR-REL-023|FR-REL-023]] Security policy (should)
- [[../release/spec#FR-REL-024|FR-REL-024]] Release documentation for maintainers (should)
- [[../release/spec#FR-REL-025|FR-REL-025]] Package identities and platform coverage (must)
- [[../release/spec#FR-REL-027|FR-REL-027]] Pre-release publishing (must)
