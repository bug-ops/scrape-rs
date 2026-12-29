# API Parity Across Languages

All four libraries wrap the same Rust core, so they find the same elements and return the same text. They are not byte-for-byte identical APIs, because each follows the conventions of its language. This chapter is the lookup table for translating code between Rust, Python, Node.js, and WebAssembly, and for the differences that can bite.

## Naming rules

| Aspect | Rust | Python | Node.js | WebAssembly |
|--------|------|--------|---------|-------------|
| Method case | `snake_case` | `snake_case` | `camelCase` | `camelCase` |
| HTML getters | `inner_html()`, `outer_html()` | `inner_html`, `outer_html` | `innerHTML`, `outerHTML` | `innerHTML`, `outerHTML` |
| Absent value | `None` | `None` | `null` | `undefined` |
| Package | `scrape-core` | `fast-scrape` (import `scrape_rs`) | `@fast-scrape/node` | `@fast-scrape/wasm` |
| Setup | none | none | none | `await init()` |
| Types | rustdoc | `.pyi` stubs, `py.typed` | `index.d.ts` | `scrape_wasm.d.ts` |

## Module-level items

| Task | Rust | Python | Node.js | WebAssembly |
|------|------|--------|---------|-------------|
| Parse a string | `Soup::parse(html)` or `parse_with_config` | `Soup(html, config=None)` | `new Soup(html, config?)` | `new Soup(html, config?)` |
| Parse a file | `Soup::from_file(path)` | `Soup.from_file(path, config=None)` | `Soup.fromFile(path, config?)` | not available |
| Parse a fragment | `parse_fragment[_with_context\|_with_config]` | `Soup.parse_fragment(html, context=None, config=None)` | `Soup.parseFragment(html, context?, config?)` | `Soup.parseFragment(html, context?, config?)` |
| Compile a selector | `CompiledSelector::compile(sel)` | `compile_selector(sel)` | `CompiledSelector.compile(sel)` | `CompiledSelector.compile(sel)` |
| Parse a batch | `parallel::parse_batch_with_config` | `parse_batch(docs, n_threads=None, config=None)` | `parseBatch(docs, config?)` | `parseBatch(docs, config?)` (sequential) |
| Parse bytes | `Soup::parse_bytes(bytes, &options, config)` | `Soup.from_bytes(data, encoding=None, *, fallback=None, config=None)` | `Soup.fromBytes(data, options?, config?)` | `Soup.fromBytes(data, options?, config?)` |
| Parse a fragment from bytes | `Soup::parse_fragment_bytes(bytes, &options, context, config)` | `Soup.parse_fragment_bytes(data, encoding=None, *, context=None, fallback=None, config=None)` | `Soup.parseFragmentBytes(data, options?, context?, config?)` | `Soup.parseFragmentBytes(data, options?, context?, config?)` |
| Parse a batch of bytes | `parallel::parse_batch_bytes(&docs, &options, &config)` | `parse_batch_bytes(docs, encoding=None, *, fallback=None, n_threads=None, config=None)` | `parseBatchBytes(docs, options?, config?)` | `parseBatchBytes(docs, options?, config?)` (sequential) |
| Parse XML | `Soup::parse_xml(xml, config)` (feature `xml`) | `Soup.parse_xml(xml, config=None)` | `Soup.parseXml(xml, config?)` | `Soup.parseXml(xml, config?)` |
| Stream | `StreamingSoup` (feature `streaming`) | `StreamingSoup` | `StreamingSoup` | `StreamingSoup` |
| Stream handlers | `on_element`, `on_text`, `on_end_tag`, `on_doctype`, `on_comment`, `on_document_end`, `on_pass_through` | same | `onElement`, `onText`, `onEndTag`, `onDoctype`, `onComment`, `onDocumentEnd`, `onPassThrough` | same as Node.js |
| Stream encoding and pass-through | `StreamingConfig::encoding`, `on_memory_limit`, `stats().passed_through` | `encoding=`, `pass_through_on_memory_limit=`, `passed_through` | `encoding`, `passThroughOnMemoryLimit`, `passedThrough` | same as Node.js |
| Async parse | n/a | n/a | `Soup.parseAsync`, `Soup.fromFileAsync`, `parseBatchAsync` | not available |
| Version | n/a | `scrape_rs.__version__` | `version()` | `version()` |
| Config type | `SoupConfig` + builder | `SoupConfig(...)` | plain object | `SoupConfig` class with setters |

## `Soup`

| Member | Rust | Python | Node.js / WebAssembly |
|--------|------|--------|-----------------------|
| First match | `find(sel)` | `find(sel)` | `find(sel)` |
| All matches | `find_all(sel)`, `select(sel)` | `find_all`, `select` | `findAll`, `select` |
| Compiled | `find_compiled`, `select_compiled` | same | `findCompiled`, `selectCompiled` |
| Text of matches | `select_text(sel)` | `select_text` | `selectText` |
| Attribute of matches | `select_attr(sel, a)` | `select_attr` | `selectAttr` |
| Root element | `root()` | `root` | `root` |
| Title | `title()` | `title` | `title` |
| All text | `text()` | `text` | `text` |
| Joined text | `text_with(&options)` | `get_text(separator="", strip=False)` | `getText({ separator, strip })` |
| Detected encoding | returned by `parse_bytes` | `encoding` | `encoding` |
| Serialize | `to_html()` | `to_html()` | `toHtml()` |
| Node count | `document().len()` | `len(soup)` | `length` |

## `Tag`

| Member | Rust | Python | Node.js / WebAssembly |
|--------|------|--------|-----------------------|
| Name | `name()` | `name` | `name` |
| Text | `text()` | `text` | `text` |
| Joined text | `text_with(&options)` | `get_text(...)` | `getText(...)` |
| Inner / outer HTML | `inner_html()`, `outer_html()` | `inner_html`, `outer_html` | `innerHTML`, `outerHTML` |
| Attribute | `get(n)` | `get(n, default=None)`, `tag[n]` | `get(n)`, `attr(n)` |
| Has attribute | `has_attr(n)` | `has_attr(n)`, `n in tag` | `hasAttr(n)` |
| All attributes | `attrs()` | `attrs` | `attrs` |
| Classes | `classes()`, `has_class(c)` | `classes`, `has_class(c)` | `classes`, `hasClass(c)` |
| Parent | `parent()` | `parent` | `parent` |
| Children | `children()` | `children` | `children` |
| Siblings | `next_sibling()`, `prev_sibling()`, `next_siblings()`, `prev_siblings()`, `siblings()` | same names as properties | `nextSibling`, `prevSibling`, `nextSiblings`, `prevSiblings`, `siblings` |
| Descendants | `descendants()` | `descendants` | `descendants` |
| Ancestors | `parents()`, `ancestors()` | `parents`, `ancestors` | `parents`, `ancestors` |
| Nearest ancestor | `closest(sel)` | `closest(sel)` | `closest(sel)` |
| Test against a selector | `matches(sel)`, `matches_compiled(c)` | `matches(sel)`, `matches_compiled(c)` | `matches(sel)`, `matchesCompiled(c)` |
| Same element | `==` | `==` | `equals(other)` |
| Scoped queries | `find`, `find_all`, `select`, `*_compiled`, `select_text`, `select_attr` | same | camelCase |
| Text nodes | `text_nodes()` | `text_nodes()` (method) | `textNodes` (getter) |
| Children by name / class | `children_by_name(n)`, `children_by_class(c)` | same | `childrenByName`, `childrenByClass` |
| Child count | `children().count()` | `len(tag)` | `length` |

## Behavior that is identical everywhere

- Blank or whitespace-only input gives an empty document, even in strict mode.
- Strict mode rejects a stray end tag and a missing doctype; passing `max_depth`, `max_attributes` or `max_extra_nodes` raises.
- `children_by_name` ignores ASCII case, and `text_nodes` returns the descendant text in document order.
- Navigation properties return elements only; `prev_*` siblings and ancestors come nearest first; `closest` excludes the element itself.
- Class matching is case-sensitive; attribute and tag names in selectors are not. `get` and `has_attr` ignore the case of a name on HTML elements only; on SVG and MathML elements, and in XML documents, they need the exact name.
- Attributes keep their source order in `attrs` and in serialized HTML; of duplicate names the first one wins. JavaScript objects are the exception: in Node.js and WebAssembly, `attrs` lists integer-like names first (`1`, `2`, then the rest).
- Text inside `<script>`, `<style>`, and the other raw text elements of HTML is serialized as written, without escaping.
- An invalid selector gives the same error text, for example `invalid selector at line 1, column 4: unexpected end of input`.
- Defaults: `max_depth` 512, `max_attributes` 1024, `max_extra_nodes` 100000, everything else `false`.

The bindings run shared test fixtures against the same expected results as Rust, which is what keeps the core behaviors aligned.

## Differences to remember

| Topic | Difference |
|-------|------------|
| Python truthiness | A `Tag` is always truthy; a `Soup` of an empty document is falsy |
| Python `from_file` | I/O errors are `ValueError`, not `OSError` |
| Python `attr()` | Missing: use `get` or `tag[name]` |
| JavaScript identity | `===` between two lookups of the same element is `false`; use `equals` |
| Node.js `compileSelector` | No such function: use `CompiledSelector.compile` |
| Threads | Python and Node.js parse batches in parallel; WebAssembly is sequential |
| Rust `Soup::parse` | Never fails (input over a parse limit gives an empty document); other languages raise |

## Only in some languages

| Capability | Available in |
|------------|--------------|
| `explain`, `Filter`, `HtmlSerializer`, streaming end-tag handlers | Rust |
| `--explain`, interactive mode, URL fetching | CLI |
| Dict-like `tag["x"]`, iteration, `len()`, `==`, hashing | Python |
| File parsing | Rust, Python, Node.js, CLI |
| Async parsing | Node.js |
| Parallel batches | Rust, Python, Node.js, CLI |

## What's Next

Moving from another library? The [migration guides](../migration/overview.md) map familiar calls onto this API.
