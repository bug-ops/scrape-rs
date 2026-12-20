---
tags: [sdd, plan, soup-api]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[tasks]]", "[[../product/SRS]]", "[[../query/plan]]"]
---

# Soup API Implementation Plan

## 1. Architecture

```mermaid
graph TD
    Consumers["CLI / scrape-py / scrape-node / scrape-wasm"] --> Soup
    Soup["soup.rs: Soup, SoupConfig, SoupConfigBuilder"] --> Parser["parser: Html5everParser, fragment, ParseConfig"]
    Soup --> Doc["dom::Document (sealed arena + index)"]
    Soup --> Tag["tag.rs: Tag<'a>"]
    Tag --> Query["query: find*, select_*, closest, TextNodesIter"]
    Soup --> Query
    Tag --> Ser["serialize.rs"]
    Soup --> Ser
    Ser --> Utils["utils.rs: escape_*, is_void_element"]
    Err["error.rs: Error, Source*"] --- Parser
    Err --- Query
    Lib["lib.rs re-exports"] --> Soup
    Lib --> Err
    Lib --> Ser
    Lib --> Utils
```

## 2. Key Design Decisions

| Decision | What the code does | Evidence |
|----------|-------------------|----------|
| Two-tier parse API | `Soup::parse*` swallow errors into an empty soup; `*_with_config` return `ParseResult` | `soup.rs`; changelog #321 |
| Blank input is not an error at the `Soup` layer | `is_html_whitespace` -> `Ok(Soup::empty())` in both `parse_with_config` and `parse_fragment_with_config` | `soup.rs`; `acceptance_271` |
| Config mapped to `ParseConfig` field by field | `SoupConfig::to_parse_config` | `soup.rs` |
| Arena capacity heuristic | `max(len/50, 256)` | `soup.rs::estimate_node_count` |
| `Tag` is a borrowed `Copy` handle | `(&Document, NodeId)`; all reads through `Document::get` so out-of-range ids are harmless | `tag.rs`; `acceptance_275` |
| Element-only navigation | iterators filter on `kind.is_element()` | `tag.rs` |
| `closest` starts at the parent | iterates `doc.ancestors` | `tag.rs::test_closest_does_not_match_self` |
| Scoped queries delegate to `query::*_within` | no re-implementation | `tag.rs` |
| Serialization as free functions plus trait | `serialize_node` / `serialize_inner_html` / `collect_text`; `HtmlSerializer` is a thin trait over them | `serialize.rs` |
| Template contents handled in serializer | `doc.template_contents(id).unwrap_or(id)` | `serialize.rs`; #327 |
| Escaping lives in `utils` and returns `Cow` | shared by core and bindings | `utils.rs` |
| `Error` aggregates domain errors | `#[from]` for `ParseError`, `QueryError`, `io::Error`; streaming variants feature-gated | `error.rs` |
| `non_exhaustive` on config and error types | permits additive changes | changelog #321 |
| SIMD in class checks | `#[cfg(feature = "simd")] simd::contains_class` else `split_ascii_whitespace` | `tag.rs` |

## 3. Project Structure

```
crates/scrape-core/src/
  lib.rs         module tree, crate docs, re-exports
  soup.rs        Soup, SoupConfig, SoupConfigBuilder
  tag.rs         Tag
  serialize.rs   serialize_node, serialize_inner_html, collect_text, HtmlSerializer
  error.rs       Error, Result, SourcePosition, SourceSpan, SpanContext
  utils.rs       escape_text, escape_attr, is_void_element
crates/scrape-core/tests/
  navigation.rs  acceptance_269.rs  acceptance_271.rs  acceptance_273.rs  acceptance_275.rs
  issue_322.rs   issue_327_331.rs   issue_batch_317.rs  parse_regressions.rs  phase19_edge_cases.rs
tests/shared/test_cases.json         tests/integration/mod.rs
```

(`acceptance_270.rs` and `streaming.rs` belong to the streaming capability; `acceptance_274.rs` to [[../query/plan]].)

## 4. API Design

```rust
impl Soup {
    pub fn parse(html: &str) -> Self;
    pub fn parse_with_config(html: &str, config: SoupConfig) -> ParseResult<Self>;
    pub fn from_file(path: &Path) -> Result<Self>;
    pub fn parse_fragment(html: &str) -> Self;
    pub fn parse_fragment_with_context(html: &str, context: &str) -> Self;
    pub fn parse_fragment_with_config(html: &str, context: &str, config: SoupConfig) -> ParseResult<Self>;
    pub fn find(&self, sel: &str) -> QueryResult<Option<Tag<'_>>>;     // find_all, select, find_compiled, select_compiled
    pub fn select_text(&self, sel: &str) -> QueryResult<Vec<String>>;   // select_attr
    pub fn root(&self) -> Option<Tag<'_>>;  pub fn document(&self) -> &Document;
    pub fn title(&self) -> Option<String>;  pub fn text(&self) -> String;  pub fn to_html(&self) -> String;
}
impl<'a> Tag<'a> {
    pub fn new(doc: &'a Document, id: NodeId) -> Self;
    pub fn name/get/has_attr/attrs/has_class/classes/text/text_into/inner_html/outer_html(..);
    pub fn parent/children/descendants/parents/ancestors/closest/next_sibling/prev_sibling/next_siblings/prev_siblings/siblings(..);
    pub fn find/find_all/select/find_compiled/select_compiled/select_text/select_attr/text_nodes(..);
    pub fn children_by_name(&self, &'a str);  pub fn children_by_class(&self, &'a str);
}
```

## 5. Testing Strategy

| Layer | Tests |
|-------|-------|
| Unit | `soup.rs` (config, parse, query, node-count heuristic), `tag.rs` (accessors, navigation, text_into, children_by_*), `serialize.rs`, `utils.rs`, `error.rs` |
| Integration | `tests/navigation.rs` (8 tests), `acceptance_269/271/273/275.rs`, `issue_322.rs`, `issue_327_331.rs`, `issue_batch_317.rs`, `parse_regressions.rs`, `phase19_edge_cases.rs` |
| Cross-binding | `tests/shared/test_cases.json` (36 cases) executed by `tests/integration/mod.rs`, `crates/scrape-py/tests/test_shared.py`, `crates/scrape-wasm/tests/shared.rs` |
| Doc-tests | `lib.rs`, `soup.rs`, `tag.rs`, `serialize.rs`, `utils.rs` |
| Gaps | `from_file`, fragment contexts, `parse_fragment_with_config` blank input, serialization of `<script>`/`<style>`, attribute order determinism, `Tag` cross-document equality |

## 6. Performance

- Arena pre-sizing from input length; `Tag` handles are `Copy` and allocation-free; `text_into` avoids allocation on reuse.
- Class checks use SIMD when the feature is on.
- `Soup::find*` benefit from the index fast path ([[../query/plan]]).
- Benchmarks: `crates/scrape-core/benches/` (not re-read here).

## 7. Security

- No `unsafe`; no cryptography (no PQC concern in this capability).
- Output escaping via `utils`; known gap for raw-text elements ([[spec#9. Open Questions]]).
- Depth bound (`max_depth`) protects the recursive serializer and text collector for parsed input.
- `from_file` reads the whole file into memory; it has no size limit (callers own that policy).

## 8. Constitution Compliance

| Rule | Status |
|------|--------|
| `unsafe_code = "deny"` | compliant |
| no `unwrap`/`expect` in non-test code | compliant in read modules |
| `missing_docs = "warn"` | public API documented |
| pedantic + nursery clippy | CI-enforced; `soup.rs` uses `#[expect(clippy::needless_pass_by_value, reason = ..)]` |
| No `#[allow]` | compliant |
| Type safety | typed `Error`, `NodeId` handles, `non_exhaustive` config; `Tag::children_by_*` take `&'a str` tied to the iterator lifetime |
| English docs/comments | compliant |

## 9. Risks

| Risk | Impact | Mitigation |
|------|--------|-----------|
| Non-deterministic attribute order | flaky snapshots, cache keys | T-SOUP-031 |
| Script/style text escaped | corrupted round trips | T-SOUP-030 |
| Silent empty soup on depth overflow | data loss unnoticed | document; prefer `parse_with_config` |
| Public re-export drift between crate root and bindings | binding breakage | shared fixture suite |
| Recursion in serializer for hand-built deep documents | stack overflow | bound in `Building` API or iterative serializer |

## 10. Contracts

| Item | Preconditions | Postconditions | Undefined / unspecified |
|------|---------------|----------------|-------------------------|
| `Soup::parse` | any `&str` | returns a sealed `Soup`; never panics; empty on blank input or parse error | which parse error occurred |
| `Soup::parse_with_config` | any `&str`, any config | `Ok` on success or blank; `Err(ParseError)` on depth/strict failure | `max_depth = 0` behavior (not tested) |
| `Soup::from_file` | readable UTF-8 file | `Ok(Soup)` equal to `Soup::parse(contents)`; `Err(Error::Io)` otherwise | non-UTF-8 files return `Io(InvalidData)` |
| `Soup::parse_fragment*` | context is an element name | root is the first parsed element, parentless, indexed | unknown context names (delegated to html5ever) |
| `Soup::find*/select*` | any selector | per [[../query/plan#10. Contracts]] | n/a |
| `Soup::title` | none | first `<title>` text or `None` | multiple titles (first wins) |
| `Soup::text` / `to_html` | none | root text / root outer HTML, empty for empty soup | doctype dropped |
| `Tag::new` | none | total handle; unknown ids behave as an empty node | handle outlives nothing: borrows `&Document` |
| `Tag` navigation | none | elements only, document order (`prev_*` nearest first) | n/a |
| `Tag::closest` | selector valid | nearest proper ancestor match | n/a |
| `Tag::text_into` | `buf` any string | appends; never clears | n/a |
| `Tag::children_by_*` | `name`/`class` outlive the iterator | direct children only | n/a |
| `serialize_node` | any `NodeId` | well-formed HTML fragment for known ids, nothing otherwise | attribute order; raw-text escaping |
| `collect_text` | any `NodeId` | appends all descendant text | n/a |
| `escape_text` / `escape_attr` | any `&str` | `Cow::Borrowed` iff no special char | n/a |
| `is_void_element` | lowercase tag name expected | true for the 14 HTML void names | uppercase input returns false |
| `Error` | n/a | `Display` messages as in FR-SOUP-039; `source()` set for `Parse`, `Query`, `Io` | variant set grows (`non_exhaustive`) |
