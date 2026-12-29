---
tags:
  - sdd
  - plan
  - parser
created: 2026-12-20
status: reverse-engineered
related:
  - "[[spec]]"
  - "[[tasks]]"
  - "[[../dom/plan]]"
  - "[[../product/SRS]]"
---

# Parser Implementation Plan

## 1. Architecture

```mermaid
flowchart TD
    Soup["Soup::parse*_with_config (soup.rs)"] -->|"blank check, SoupConfig"| P["Html5everParser"]
    Soup -->|"fragment"| F["fragment::parse_fragment_impl"]
    P --> PD["sink::parse_html_document"]
    F --> PF["sink::parse_html_fragment"]
    PD --> FD["feed::feed (short pieces)"]
    PF --> FD
    FD --> H5["html5ever tokenizer + tree builder"]
    H5 -->|"TreeSink callbacks"| S["DocBuilderSink (RefCell&lt;SinkInner&gt;)"]
    S --> D["DocumentImpl&lt;Building&gt;"]
    S -->|"check(): limits, strict"| E["ParseError"]
    D -->|"build()"| Doc["Document (Queryable)"]
    PF --> FF["finish_fragment: unwrap html/body, pick root"]
    FF --> Doc
    E --> Err["Error::Parse (error.rs)"]
```

## 2. Key Design Decisions

| Decision | What the code does | Why | Source |
|---|---|---|---|
| Custom `TreeSink` | `DocBuilderSink` implements html5ever `TreeSink` with `Handle = SinkHandle` | drop `markup5ever_rcdom` (`Rc`/`RefCell`), write straight into the arena | `parser/sink.rs` |
| `SinkHandle::Phantom` | filtered comments/PIs get a handle never inserted | keep html5ever happy without tree nodes | `sink.rs` |
| `SinkHandle::Template` | pairs element with detached contents node | templates are inert content (#327) | `sink.rs` |
| Interior mutability | `RefCell<SinkInner>` plus separate `RefCell<ElementNames>` | `TreeSink` takes `&self`; `elem_name` must borrow independently | `sink.rs` |
| Depth tracked per node | `depth_map: NodeTable<u32>` (a vector indexed by node id), node dropped when over | bound nesting even when nodes are moved afterwards (#321) | `sink.rs` |
| Error policy in one place | `SinkInner::check`: the first passed limit, else the first html5ever error if strict | one rule for documents and fragments | `sink.rs` |
| Only first errors kept | one `passed_limit` and one `strict_error` | O(1) memory | `sink.rs` |
| Piecewise feeding | the input goes to the tokenizer in short pieces; the parse stops at the first passed limit | a limit acts while the input is read | `feed.rs` |
| Element budget | each element costs from a budget of half the input length plus `max_extra_nodes` | bound the tree against the input | `sink.rs` |
| Whitespace run machine | `pending_blank`, `blank_before_table`, `TextSlot`, `skip_comment` | html5ever chunks one run at line breaks and char refs; blank chunks cannot be judged alone (#322) | `sink.rs` |
| Leading comments buffered | `leading_comments`, adopted by first element | comment must not be the root (#321) | `sink.rs` |
| Fragment unwrapping | `finish_fragment` picks single retained child or container; `root_depth` 1 for `html` context else 2 | no hidden parent, same depth budget (#318, #331) | `sink.rs` |
| Parser trait sealed, one impl | `Html5everParser` unit struct | single spec-compliant implementation, room for growth | `parser/mod.rs`, `html5.rs` |
| Blank input check outside html5ever | `is_html_whitespace` using `trim_ascii` | NBSP/U+3000 are content (#317) | `parser/mod.rs` |

## 3. Project Structure

```
crates/scrape-core/src/parser/
  mod.rs        Parser, is_html_whitespace, re-exports
  html5.rs      Html5everParser
  sink.rs       DocBuilderSink, SinkInner, SinkHandle, parse_html_document/fragment, finish_fragment
  feed.rs       piecewise tokenizer feeding, attribute count of open tags
  fragment.rs   parse_fragment_impl (+ unit tests)
  error.rs      ParseError, ParseResult (+ unit tests)
  tests.rs      parser-level unit tests
  limit_tests.rs  parse limits and piecewise parsing
crates/scrape-core/src/error.rs     Error::Parse, SourcePosition, SourceSpan, SpanContext
crates/scrape-core/src/soup.rs      high-level wrappers (see [[../soup-api/plan]])
crates/scrape-core/tests/           parse_regressions.rs, issue_322.rs, issue_327_331.rs, issue_batch_317.rs,
                                    acceptance_269.rs, acceptance_271.rs, acceptance_273.rs, phase19_edge_cases.rs
```

`parser` is a private module (`mod parser;` in `lib.rs`); only `Html5everParser`, `ParseError`, `ParseResult`, `Parser` are re-exported. `sink` and `fragment` are `pub mod` inside it, hence reachable only within the crate.

## 4. API Design

Public: `Parser::{parse, parse_with_config}`, `Html5everParser::parse_with_config_and_capacity`, `ParseError` (+ `line`), `ParseResult`, `Error::Parse`, `SourcePosition`, `SourceSpan`, `SpanContext`.

Crate-internal: `parser::fragment::parse_fragment_impl`, `parser::sink::{parse_html_document, parse_html_fragment, DocBuilderSink, SinkHandle}`, `parser::is_html_whitespace`.

Binding behaviour (outside this crate): constructors and batch parsing raise on `ParseError` (see CHANGELOG #321).

## 5. Testing Strategy

| Level | Tests |
|---|---|
| Parser unit | `parser/tests.rs` (about 18), `parser/fragment.rs` (12), `parser/error.rs` (8), `parser/sink.rs` (4), `error.rs` (9) |
| Tree-construction regressions | `tests/parse_regressions.rs` (leading comment root, exact depth boundaries, adoption agency bypass) |
| Whitespace/text | `tests/issue_322.rs` (10: char refs, CRLF, foster parenting, fragments, linear time, comment independence) |
| Non-ASCII space and fragment root, trailing comments | `tests/issue_batch_317.rs` |
| Template contents and fragment depth | `tests/issue_327_331.rs` |
| Parse limits and piecewise parsing | `parser/limit_tests.rs` |
| Config errors | `tests/acceptance_271.rs` (depth in both modes, foster-parented depth, fragment depth, strict stray end tag, batch) |
| Error chain | `tests/acceptance_273.rs` |
| Fragment indexing | `tests/acceptance_269.rs` |
| Malformed/large inputs | `tests/phase19_edge_cases.rs` (`test_unclosed_tags`, `test_mismatched_tags`, `test_very_deep_nesting`, `test_large_document_with_many_elements`) |

Gaps: missing-doctype strict rejection, namespaced attribute keys, `add_attrs_if_missing`, MathML integration points, multi-root fragment container tag, `parse_with_config_and_capacity`.

## 6. Performance

- Single pass over input; `StrTendril` accumulation avoids rescanning previous chunks (linear whitespace handling).
- Arena capacity from `estimate_node_count` for documents; 64 for fragments.
- `depth_map` is a vector indexed by node id per parse (no hashing); `names` releases the `QualName` of an element the tree builder no longer refers to.
- `recalc_subtree_depths` re-walks moved subtrees; adoption-agency worst cases are bounded by the depth limit that aborts the parse.

## 7. Security

- Depth limit (default 512) applies to all attach and move paths; protects recursive consumers (serialization, bindings) from stack exhaustion (see [[spec#FR-PARSE-017]]).
- `max_attributes` (default 1024) and `max_extra_nodes` (default 100000) bound attributes per tag and the growth of the tree (see [[spec#FR-PARSE-041]], [[spec#FR-PARSE-042]]).
- Only the first parse error is stored; no unbounded error list.
- No `unsafe`; input is validated UTF-8 `&str`.
- No cryptography involved; no post-quantum concern in this capability.
- Panic surface: `get_template_contents` on non-template handle.

## 8. Constitution Compliance

| Rule | Status |
|---|---|
| `unsafe_code = deny` | compliant |
| no `unwrap`/`expect` | compliant in production code; tests use them; one explicit `panic!` in `TreeSink::get_template_contents` |
| `missing_docs = warn` | public items documented; `SinkHandle`/`DocBuilderSink` documented though crate-private |
| pedantic + nursery | compliant; `SoupConfig` `#[non_exhaustive]` forces builder/struct-update usage |
| `expect` with reason, no `allow` | compliant |
| Pre-1.0: minimal surface | compliant |

## 9. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| html5ever upgrade changes `TreeSink` contract or error strings | strict-mode behaviour and text-run assumptions shift | keep `issue_322.rs` and `acceptance_271.rs` as guards |
| Whitespace state machine complexity (`pending_blank`, `blank_before_table`) | subtle text-loss bugs | property-style tests across `preserve_whitespace` x `include_comments` |
| Silent error swallowing in `Soup::parse` | empty results for hostile input | document; prefer `parse_with_config` |
| Strict-mode doctype rule untested | regression unnoticed | add test (T-PARSE-021) |

## 10. Contracts

| Item | Preconditions | Postconditions | Undefined / unspecified |
|---|---|---|---|
| `Parser::parse(html)` | none | `Ok(Document)` with parsed tree, or `Err(EmptyInput)` for blank; default config | document root may be absent only for fragments |
| `Parser::parse_with_config(html, cfg)` | `cfg` any (`max_depth` may be 0) | `Ok` only if no limit of `cfg` is passed and (not strict or no html5ever parse error); doc is `Queryable` with index | which html5ever error is "first" depends on html5ever |
| `parse_with_config_and_capacity` | capacity is a hint | same as above | capacity 0 allowed |
| `parse_fragment_impl(html, ctx, cfg)` | `ctx` is any local name (HTML namespace) | `Err(EmptyInput)` for blank; otherwise root is single child, or a container, or none if nothing retained; root has no parent | container tag for multi-root fragments; behaviour for exotic context names |
| `SoupConfig::default()` | n/a | depth 512, attributes 1024, extra nodes 100000, all flags false | adding fields is non-breaking (`non_exhaustive`) |
| `is_html_whitespace(s)` | n/a | true iff `s.trim_ascii()` is empty | VT (U+000B) is not whitespace |
| `ParseError::line()` | n/a | line of `MaxDepthExceeded`/`TooManyAttributes`/`TooManyNodes`/`MalformedHtml`/`MalformedXml`, else `None` | fragment lines count from the fragment start |
| `DocBuilderSink` (internal) | single use, one parse | consumed by `finish_document`/`finish_fragment` | reuse after finish impossible by ownership |
| `Error::Parse` | n/a | Display `failed to parse HTML`, `source()` is the `ParseError` | n/a |
