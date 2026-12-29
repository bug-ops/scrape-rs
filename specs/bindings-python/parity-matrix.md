---
tags: [sdd, spec, bindings, parity]
created: 2026-12-20
status: reverse-engineered
related: ["[[spec]]", "[[plan]]", "[[tasks]]", "[[../bindings-node/spec]]", "[[../bindings-wasm/spec]]", "[[../product/SRS]]"]
---

# Cross-binding API parity matrix

Reverse-engineered from `crates/scrape-core/src/{soup,tag}.rs`, `crates/scrape-py/src/*.rs`, `crates/scrape-node/src/*.rs`, `crates/scrape-wasm/src/*.rs` at version 0.3.0. Legend: `=` same behavior, `~` renamed or shape differs, `-` missing, `n/a` not applicable to the platform. Linked from [[spec#10 See Also|bindings-python spec]], [[../bindings-node/spec|bindings-node spec]] and [[../bindings-wasm/spec|bindings-wasm spec]].

## 1. Naming rules

| Aspect | Rust core | Python | Node.js | WASM |
|---|---|---|---|---|
| Method case | snake_case | snake_case | camelCase (`findAll`) | camelCase (`findAll`) |
| HTML getters | `inner_html()`, `outer_html()` | `inner_html`, `outer_html` (properties) | `innerHTML`, `outerHTML` (uppercase HTML) | `innerHTML`, `outerHTML` |
| Absent value | `Option::None` | `None` | `null` | `undefined` |
| Package | `scrape-core` | `fast-scrape` (import `scrape_rs`) | `@fast-scrape/node` | `@fast-scrape/wasm` |
| Runtime handle | `&Document` borrow | `Arc<Soup>` | `Arc<Soup>` | `Rc<Soup>` (single thread) |
| Typing artifact | rustdoc | `__init__.pyi` (hand-written) + `py.typed` | `index.d.ts` (napi generated, CI-diffed) | `pkg/scrape_wasm.d.ts` (wasm-bindgen generated); `js/index.d.ts` hand-written, name-checked only |

## 2. Module level

| Member | Rust core | Python | Node.js | WASM | Behavioral difference |
|---|---|---|---|---|---|
| Parse batch | `parallel::parse_batch_with_config` | `parse_batch(documents, n_threads=None, config=None)` | `parseBatch(documents, config?)` | `parseBatch(documents, config?)` | WASM is sequential; Python optional private rayon pool; all raise `document <index>: <cause>` for the first failing index (Python `ValueError`, Node `Error` code `InvalidArg`, WASM `Error`) |
| Parse batch of bytes | `parallel::parse_batch_bytes` | `parse_batch_bytes` | `parseBatchBytes` | `parseBatchBytes` | WASM is sequential |
| Compile selector | `CompiledSelector::compile` | `compile_selector(selector)` (function) | `CompiledSelector.compile(selector)` (static factory) | `CompiledSelector.compile(selector)` (static) | Python has no static `compile`; Node and WASM have no free function `compile_selector` |
| Version | none (`CARGO_PKG_VERSION` internal) | `__version__` (attribute) | `version()` (function) | `version()` (function) | shape differs |
| Initialization | n/a | n/a | n/a (loader `index.js`) | `init()` named export + default `initWasm()`; start function installs panic hook | WASM requires `await init()` before use |
| Config type | `SoupConfig` + builder | `SoupConfig` class | `SoupConfig` plain-object interface (all fields optional) | `SoupConfig` class (getters/setters, no-arg constructor) | see section 3 |
| Internal iterator class | iterator traits | `PyTagIterator` registered in `_core`, not exported, not stubbed | n/a | n/a | Python only |

## 3. SoupConfig

| Field | Default | Rust core | Python | Node.js | WASM |
|---|---|---|---|---|---|
| max depth | 512 | `usize` | `max_depth: int` (usize; negative raises `OverflowError`) | `maxDepth?: number` (u32) | `maxDepth: number` (u32) |
| strict mode | false | `bool` | `strict_mode` | `strictMode?` | `strictMode` |
| preserve whitespace | false | `bool` | `preserve_whitespace` | `preserveWhitespace?` | `preserveWhitespace` |
| include comments | false | `bool` | `include_comments` | `includeComments?` | `includeComments` |
| Construction | `SoupConfig::builder()...build()` (`#[non_exhaustive]`) | `SoupConfig(max_depth=512, strict_mode=False, ...)` kwargs, mutable properties, `__repr__` | object literal `{ maxDepth: 256 }`; unknown keys ignored | `new SoupConfig()` then setters; one object serves any number of documents | |

## 4. Soup

| Member | Rust core | Python | Node.js | WASM | Notes |
|---|---|---|---|---|---|
| Parse string | `Soup::parse` (infallible), `parse_with_config` -> `Result` | `Soup(html, config=None)` | `new Soup(html, config?)` | `new Soup(html, config?)` | bindings always call `parse_with_config`, so default config also raises on max depth overflow |
| Parse file | `Soup::from_file(&Path)` | `Soup.from_file(path, config=None)` static, `str` or `os.PathLike[str]`; `ValueError` | `Soup.fromFile(path, config?)` factory; `Error` code `GenericFailure` | **-** (no filesystem) | error class differs |
| Parse fragment | `parse_fragment`, `parse_fragment_with_context`, `parse_fragment_with_config` | `Soup.parse_fragment(html, context=None, config=None)` | `Soup.parseFragment(html, context?, config?)` | `Soup.parseFragment(html, context?, config?)` | context defaults to `"body"` in all three |
| Parse fragment bytes | `parse_fragment_bytes` | `Soup.parse_fragment_bytes` | `Soup.parseFragmentBytes` | `Soup.parseFragmentBytes` | Python takes `context` by keyword |
| Parse XML | `parse_xml` (feature `xml`) | `Soup.parse_xml` | `Soup.parseXml` | `Soup.parseXml` | |
| find | `find(sel) -> QueryResult<Option<Tag>>` | `find` -> `Tag \| None`, `ValueError` | `find` -> `Tag \| null`, throws | `find` -> `Tag \| undefined`, throws | |
| find all | `find_all` | `find_all` | `findAll` | `findAll` | |
| select | `select` (alias) | `select` | `select` | `select` | alias of find_all in all |
| compiled | `find_compiled`, `select_compiled` | `find_compiled`, `select_compiled` | `findCompiled`, `selectCompiled` | `findCompiled`, `selectCompiled` | |
| extraction | `select_text`, `select_attr` | `select_text`, `select_attr` (`list[str \| None]`) | `selectText`, `selectAttr` (`(string \| null)[]`) | `selectText`, `selectAttr` (`(string \| undefined)[]`) | missing attr: `None`/`null`/`undefined` |
| root | `root()` | `root` property | `root` getter | `root` getter | |
| title | `title()` | `title` property | `title` getter | `title` getter | |
| text | `text()` | `text` property | `text` getter | `text` getter | |
| to html | `to_html()` | `to_html()` method | `toHtml()` method | `toHtml()` method | |
| node count | `document().len()` | `len(soup)` (`__len__`) | `length` getter (u32 saturating) | `length` getter | |
| string forms | `Display` n/a | `__str__` = `to_html()`, `__repr__` = `Soup(nodes=N)` | none | none | Python only |
| document access | `document()` | - | - | - | internal arena not exposed (by design) |

## 5. Tag

| Member | Rust core | Python | Node.js | WASM | Notes |
|---|---|---|---|---|---|
| name | `name() -> Option<&str>` | `name` | `name` | `name` | lowercase tag name |
| text | `text()` | `text` | `text` | `text` | |
| inner/outer html | `inner_html()`, `outer_html()` | `inner_html`, `outer_html` | `innerHTML`, `outerHTML` | `innerHTML`, `outerHTML` | |
| get attribute | `get(attr)` | `get(name)` | `get(name)` and `attr(name)` | `get(name)` and `attr(name)` | Python has **no** `attr` alias |
| has attribute | `has_attr` | `has_attr` | `hasAttr` | `hasAttr` | |
| attributes map | `attrs() -> Option<&HashMap>` | `attrs` -> `dict` | `attrs` -> `Record<string,string>` (plain object from `HashMap`) | `attrs` -> plain `Object` (hand-written d.ts: `Record<string,string>`) | key order unspecified (HashMap) |
| class | `has_class`, `classes()` | `has_class`, `classes` | `hasClass`, `classes` | `hasClass`, `classes` | ASCII-whitespace token split |
| parent | `parent()` | `parent` | `parent` | `parent` | |
| children | `children()` | `children` | `children` | `children` | elements only |
| siblings 1 | `next_sibling`, `prev_sibling` | `next_sibling`, `prev_sibling` | `nextSibling`, `prevSibling` | `nextSibling`, `prevSibling` | |
| siblings n | `next_siblings`, `prev_siblings`, `siblings` | same, as properties | `nextSiblings`, `prevSiblings`, `siblings` getters | same getters | `prev*` in reverse order, `siblings` document order excluding self |
| descendants | `descendants()` | `descendants` | `descendants` | `descendants` | |
| ancestors | `parents()`, `ancestors()` | `parents`, `ancestors` | `parents`, `ancestors` | `parents`, `ancestors` | nearest first |
| closest | `closest(sel)` | `closest` | `closest` | `closest` | excludes self |
| scoped query | `find`, `find_all`, `select`, `find_compiled`, `select_compiled`, `select_text`, `select_attr` | same names | camelCase | camelCase | |
| text nodes | `text_nodes()` iterator | `text_nodes()` **method** | `textNodes` **getter** | `textNodes` **getter** | shape differs: method vs getter; all return descendants in document order |
| children by name | `children_by_name` | `children_by_name` | `childrenByName` | `childrenByName` | ASCII case-insensitive on all |
| children by class | `children_by_class` | `children_by_class` | `childrenByClass` | `childrenByClass` | |
| child count | `children().count()` | `len(tag)` (`__len__`) | `length` getter | `length` getter | |
| iteration | iterator | `for child in tag` (`__iter__`, thread-safe iterator) | - | - | Python only |
| attribute indexing | n/a | `tag["href"]` (`KeyError`), `"href" in tag` | - | - | Python only |
| equality / hash | `==` same document + node | `==` same soup + node, `hash()` | `equals(other)` (`===` is always false between two wrappers) | `equals(other)` | |
| matches selector | `matches`, `matches_compiled` | `matches`, `matches_compiled` | `matches`, `matchesCompiled` | `matches`, `matchesCompiled` | against the whole document |
| string forms | n/a | `str(tag)` = outer HTML, `repr` = `Tag('name')` | none | none | |
| node id, document ref, `text_into` | `node_id()`, `document()`, `text_into()` | - | - | - | not exposed |

## 6. Errors

| Failure | Rust core | Python | Node.js | WASM |
|---|---|---|---|---|
| invalid selector | `QueryError::InvalidSelector { message, span }`, Display `invalid selector[ at pos]: msg` | `ValueError` with core Display text | `Error` status `InvalidArg`, core Display text | `Error` with core Display text |
| parse failure (strict, max depth) | `ParseError` | `ValueError(<Display>)` | `Error` `InvalidArg` | `Error` |
| file I/O | `Soup::from_file` -> crate `Error` (I/O) | `ValueError("Failed to read file: ...")` | `Error` `GenericFailure`, `I/O error: ...` | n/a |
| batch element failure | `Vec<ParseResult<Soup>>` | `ValueError("document N: ...")` | `Error` `InvalidArg` `document N: ...` | `Error` `document N: ...` |
| thread pool | n/a | `RuntimeError` | n/a | n/a |
| missing attribute via indexing | n/a | `KeyError` | n/a | n/a |

## 7. Behavioral guarantees shared by all bindings

- Blank or ASCII-whitespace-only input yields an empty document in every binding (`root` is none, `find("p")` is none) even with `strictMode`; covered by acceptance tests in each binding.
- Strict mode rejects a stray end tag; `max_depth` overflow raises; `children_by_name` ignores ASCII case; `text_nodes` returns descendant text in document order (acceptance tests: `crates/scrape-py/tests/test_acceptance_bindings.py`, `crates/scrape-node/tests/acceptance.test.js`, `crates/scrape-wasm/tests/acceptance.rs`).
- Shared fixture `tests/shared/test_cases.json` (version "1.0", 5 suites, 36 cases) is executed by `crates/scrape-py/tests/test_shared.py`, `crates/scrape-node/tests/shared.test.js`, `crates/scrape-wasm/tests/shared.rs` and `tests/integration/mod.rs` (Rust). Assertion methods: `find`, `find_all`, `find_then` (chains parent/children/next_sibling/prev_sibling/descendants), `text`, `title`, `scoped_find`, `scoped_find_all`. Not covered by the shared fixture: compiled selectors, `select_text`/`select_attr`, fragments, config, batch, `closest`, `*_siblings`, `parents`, `text_nodes`, error cases.

Streaming: all bindings expose `on_element`, `on_text`, `on_end_tag`, `on_doctype`, `on_comment`, `on_document_end`, `on_pass_through` (camelCase in JS), the encoding and pass-through options and the `passed_through` flag. The end tag and pass-through objects (`StreamingEndTag`, `StreamingPassThrough`) can be used only inside their handler.

## 8. Gaps summary

| ID | Gap | Affected |
|---|---|---|
| G-02 | `Tag.attr()` alias missing in Python | PY |
| G-03 | `text_nodes` method vs getter shape | PY vs NODE/WASM |
| G-04 | `fromFile` absent in WASM (expected) | PY, WASM |
| G-06 | `null` vs `undefined` vs `None` | all (by design) |
| G-07 | No iteration / string forms in JS bindings | NODE, WASM |
| G-10 | Resolved by #343: the book says "familiar, not identical" and lists the differences (`book/src/bindings/parity.md`) | docs |
