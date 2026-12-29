---
tags: [sdd, plan, query]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[tasks]]", "[[../product/SRS]]", "[[../soup-api/plan]]"]
---

# Query Engine Implementation Plan

## 1. Architecture

```mermaid
graph TD
    Soup["soup.rs / tag.rs (soup-api)"] --> Find["query/find.rs"]
    Soup --> Extr["query/extraction.rs"]
    Soup --> Compiled["query/compiled.rs"]
    Tag --> Closest["Tag::closest -> Matcher"]
    Find --> Fast{"plain #id / .class?"}
    Fast -- yes --> Index["dom/index.rs DocumentIndex"]
    Fast -- no --> Sel["query/selector.rs parse_selector"]
    Compiled --> Sel
    Sel --> SelCrate["selectors 0.44 + cssparser 0.38"]
    Find --> Match["query/matcher.rs Matcher"]
    Match --> Wrapper["ElementWrapper (impl selectors::Element)"]
    Wrapper --> Dom["dom::Document arena"]
    Extr --> Find
    Extr --> Ser["serialize::collect_text"]
    Explain["query/explain.rs"] --> Compiled
    Explain --> Spec["query/specificity.rs"]
    Explain --> Find
    Filter["query/filter.rs"] --> Dom
    Text["query/text.rs TextNodesIter"] --> Dom
    Err["query/error.rs QueryError"] --- Sel
```

## 2. Key Design Decisions

| Decision | What the code does | Why (as evidenced) | Files |
|----------|-------------------|--------------------|-------|
| Delegate matching to `selectors` | `ScrapeSelector: SelectorImpl`, `ElementWrapper: Element` adapter over the arena DOM | Reuse a spec-compliant engine instead of writing a matcher | `query/selector.rs` |
| Case-preserving newtypes | `CssString` keeps ids/classes/attr values; `CssLocalName` lowercases names | #321: `div.NavBar` must match case-sensitively | `selector.rs`, `find.rs::test_full_matcher_preserves_id_and_class_case` |
| Minimal extension grammar | Only `:link`/`:any-link`; `PseudoElement(!)` uninhabited; `:is/:where/:has` off by trait defaults | Static evaluation without browser state | `selector.rs` |
| Index fast path | `Lookup::of` recognises exactly `#plain` or `.plain`, for selector strings and once in `CompiledSelector::compile`; everything else is matched element by element | O(1) lookups; correctness guarded by `is_plain_identifier` (#274, #376) | `find.rs`, `dom/index.rs` |
| Fast path guarded by parity tests | `assert_fast_matches_full` compares with `*#x` / `*.x` | Prevent divergence on duplicates, templates, foster parenting | `tests/acceptance_274.rs` |
| One `Matcher` per search | one selector list, document and `:scope`; holds the `SelectorCaches`, two bits per node and combinator, and sibling positions counted once per group | time linear in the number of elements for combinators and counting pseudo-classes (#474) | `matcher.rs`, `find.rs` |
| Combinator limit | more than 256 combinators in one selector string are invalid | matching recurses once per combinator | `selector.rs` |
| Scoped search = descendants of scope, full-tree matching, `:scope` = scope | one matching iterator for all searches | browser `querySelectorAll` semantics | `find.rs` |
| Errors sanitized | `parse_selector` maps parser error kinds to own wording and records the position | avoid leaking internals | `selector.rs` |
| Structure via parsed components, not string scans | `Structure::of` iterates `iter_raw_match_order` | #274 F1: attribute values containing spaces/`*` must not look like combinators | `explain.rs`, `tests/acceptance_274.rs` |
| `Filter` separate from CSS | plain struct matching, `split_ascii_whitespace` for classes | BeautifulSoup-style API | `filter.rs` |
| `:empty` custom | whitespace-only text counts as empty, comments ignored | HTML-oriented scraping semantics | `selector.rs::is_empty` |

## 3. Project Structure

```
crates/scrape-core/src/query/
  mod.rs          module docs, re-exports
  selector.rs     ScrapeSelector, CssString/CssLocalName, ElementWrapper, parse_selector, matches_selector*
  matcher.rs      Matcher: memoized matching of many elements
  compiled.rs     CompiledSelector, compile_selector
  find.rs         find*/find_all*/find_within*/find_*_compiled, Lookup, is_plain_identifier
  extraction.rs   select_text(_within), select_attr(_within)
  filter.rs       Filter, find_by_filter, find_first_by_filter
  explain.rs      SelectorExplanation, OptimizationHint, explain, explain_with_document
  specificity.rs  Specificity
  text.rs         TextNodesIter
  error.rs        QueryError, QueryResult
crates/scrape-core/tests/        acceptance_274.rs, acceptance_275.rs, phase19_edge_cases.rs, navigation.rs, issue_batch_317.rs
tests/shared/test_cases.json     cross-binding fixtures (selectors, scoped_queries suites)
tests/integration/mod.rs         Rust runner of the shared fixtures (`[[test]] name = "integration"`)
```

## 4. API Design

```rust
pub fn compile_selector(selector: &str) -> QueryResult<CompiledSelector>;
pub fn find(doc: &Document, selector: &str) -> QueryResult<Option<NodeId>>;
pub fn find_all(doc: &Document, selector: &str) -> QueryResult<Vec<NodeId>>;
pub fn find_within(doc: &Document, scope: NodeId, selector: &str) -> QueryResult<Option<NodeId>>;
pub fn find_all_within(doc: &Document, scope: NodeId, selector: &str) -> QueryResult<Vec<NodeId>>;
pub fn find_compiled(doc: &Document, s: &CompiledSelector) -> Option<NodeId>;   // + all/within variants
pub fn select_text(doc: &Document, selector: &str) -> QueryResult<Vec<String>>;
pub fn select_attr(doc: &Document, selector: &str, attr: &str) -> QueryResult<Vec<Option<String>>>;
pub fn explain(selector: &str) -> QueryResult<SelectorExplanation>;
impl Filter { pub fn new() -> Self; pub fn tag/class/id/has_attr/attr(self, ..) -> Self; pub fn matches(&self, &Document, NodeId) -> bool; }
```

In `find.rs` the string and compiled functions share the private `scan`, `scan_within` and `matching` iterators; `Lookup` chooses between the index and a scan.

## 5. Testing Strategy

| Layer | Tests |
|-------|-------|
| Unit (in-file) | `selector.rs` (34 tests: parse + match for every operator), `find.rs` (36), `filter.rs` (23), `explain.rs` (12), `extraction.rs` (15), `text.rs` (7), `specificity.rs` (6), `compiled.rs` (5), `error.rs` (5) |
| Acceptance | `tests/acceptance_274.rs` (fast path parity, class tokenization, explain structure), `acceptance_275.rs` (total `Tag::new`) |
| Edge | `tests/phase19_edge_cases.rs` (malformed selectors, Unicode, deep nesting, large documents, explain variants) |
| Cross-binding | `tests/shared/test_cases.json` via `tests/integration/mod.rs` (Rust), `crates/scrape-py/tests/test_shared.py`, `crates/scrape-wasm/tests/shared.rs` |
| Doc-tests | `compiled.rs`, `find.rs`, `extraction.rs`, `filter.rs`, `query/mod.rs` |
| Gaps | `:link`, `:any-link`, `:root`, `*-of-type`, `i` flag, type-name case, `closest`-style ancestors-outside-scope |

## 6. Performance

- Plain `#id`/`.class`: hash lookup in `DocumentIndex` (`get_by_id`, `get_by_class`), no parse.
- Other selectors: one parse, one pre-order walk, one `SelectorCaches` shared across the walk; right-to-left matching by `selectors`.
- `Filter` class check uses `split_ascii_whitespace`.
- `explain` is O(selector length); asserted below 1 ms.
- Benchmarks: `crates/scrape-core/benches/` (not re-read for this spec).

## 7. Security

- No `unsafe`; no cryptography involved (no PQC concern).
- Selector errors expose position only.
- Selector length/nesting is bounded only by the `selectors`/`cssparser` crates (see [[spec#9. Open Questions]]).
- Matching is read-only; no mutation of the document.

## 8. Constitution Compliance

| Rule | Status |
|------|--------|
| `unsafe_code = "deny"` | compliant (none in `query/`) |
| No `unwrap`/`expect` outside tests | compliant in non-test code; tests use `unwrap` (allowed by clippy config for tests) |
| `missing_docs = "warn"` | public items documented; internal macro-generated types carry docs through `css_newtype!` |
| pedantic + nursery clippy | clean per CI; `#[expect(.., reason = ..)]` used in `text.rs` and `selector.rs` |
| No `#[allow]` | compliant |
| Typed errors | `QueryError` (thiserror), `QueryResult` |
| Type safety | newtypes `CssString`, `CssLocalName`; uninhabited `PseudoElement`; `NodeId` instead of indices |

## 9. Risks

| Risk | Impact | Mitigation |
|------|--------|-----------|
| Fast-path grammar drift vs full matcher | wrong results | parity tests; keep `is_plain_identifier` strict |
| `selectors` re-counts nth indices in a debug assertion | debug builds quadratic on wide lists | `debug-assertions = false` for `selectors` in the dev profile |
| `selectors` upgrade changes defaults (`parse_is_and_where`) | grammar silently widens | pin and test rejection (T-QRY-030) |
| Scoped-search semantics differ from user expectation | surprising results | documented on `find_within` and in the book (FR-QRY-019) |
| Wall-clock tests flaky | CI noise | relax thresholds (T-QRY-034) |

## 10. Contracts

| Item | Preconditions | Postconditions | Undefined / unspecified |
|------|---------------|----------------|-------------------------|
| `CompiledSelector::compile(&str)` | any UTF-8 string | `Ok` iff the string is a valid selector list in the supported grammar with at most 256 combinators; `source()` equals input | selector length is not limited |
| `find`, `find_all` | `doc` is a built `Document` | document-order, duplicate-free, elements only; `Err` only for invalid selector | behavior for `Document` built outside the parser with an unset index (index is rebuilt in `build()`; covered by `test_fast_path_on_manually_built_document`) |
| `find_within`, `find_all_within` | `scope` should be a node of `doc` | proper descendants only; unknown `scope` yields empty/None | combinators may reference nodes above scope (FR-QRY-019) |
| `find_*_compiled` | selector compiled by this crate | same results as the string form without fast path; infallible | n/a |
| `select_text`, `select_attr` (+`_within`) | as `find_all` | one entry per match, same order | n/a |
| `Filter::matches` | any `NodeId` | `false` for missing or non-element nodes; criteria ANDed | n/a |
| `find_by_filter`, `find_first_by_filter` | built document | root first, then pre-order descendants; text/comment nodes never match | n/a |
| `explain`, `explain_with_document` | any string | `Err(InvalidSelector)` or a populated explanation; `estimated_matches` only with a document | hint set stability across versions (`non_exhaustive`) |
| `Specificity` | n/a | total order by (ids, classes, elements); `value()` exact for fields < 65536 | `value()` truncates `classes`/`elements` that exceed 16 bits into neighboring fields |
| `TextNodesIter` | root any `NodeId` | text of subtree in pre-order, borrowed from the document | n/a |
| `QueryError` | n/a | `Display` stable prefix `invalid selector` | `line()`/`column()` are `None` for parser-produced errors |
