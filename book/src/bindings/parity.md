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
| Parse a batch | `parallel::parse_batch*` | `parse_batch(docs, n_threads=None)` | `parseBatch(docs, config?)` | `parseBatch(docs)` (sequential) |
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
| Serialize | `to_html()` | `to_html()` | `toHtml()` |
| Node count | `document().len()` | `len(soup)` | `length` |

## `Tag`

| Member | Rust | Python | Node.js / WebAssembly |
|--------|------|--------|-----------------------|
| Name | `name()` | `name` | `name` |
| Text | `text()` | `text` | `text` |
| Inner / outer HTML | `inner_html()`, `outer_html()` | `inner_html`, `outer_html` | `innerHTML`, `outerHTML` |
| Attribute | `get(n)` | `get(n)`, `tag[n]` | `get(n)`, `attr(n)` |
| Has attribute | `has_attr(n)` | `has_attr(n)`, `n in tag` | `hasAttr(n)` |
| All attributes | `attrs()` | `attrs` | `attrs` |
| Classes | `classes()`, `has_class(c)` | `classes`, `has_class(c)` | `classes`, `hasClass(c)` |
| Parent | `parent()` | `parent` | `parent` |
| Children | `children()` | `children` | `children` |
| Siblings | `next_sibling()`, `prev_sibling()`, `next_siblings()`, `prev_siblings()`, `siblings()` | same names as properties | `nextSibling`, `prevSibling`, `nextSiblings`, `prevSiblings`, `siblings` |
| Descendants | `descendants()` | `descendants` | `descendants` |
| Ancestors | `parents()`, `ancestors()` | `parents`, `ancestors` | `parents`, `ancestors` |
| Nearest ancestor | `closest(sel)` | `closest(sel)` | `closest(sel)` |
| Scoped queries | `find`, `find_all`, `select`, `*_compiled`, `select_text`, `select_attr` | same | camelCase |
| Text nodes | `text_nodes()` | `text_nodes()` (method) | `textNodes` (getter) |
| Children by name / class | `children_by_name(n)`, `children_by_class(c)` | same | `childrenByName`, `childrenByClass` |
| Child count | `children().count()` | `len(tag)` | `length` |

## Behavior that is identical everywhere

- Blank or whitespace-only input gives an empty document, even in strict mode.
- Strict mode rejects a stray end tag and a missing doctype; `max_depth` overflow raises.
- `children_by_name` ignores ASCII case, and `text_nodes` returns the descendant text in document order.
- Navigation properties return elements only; `prev_*` siblings and ancestors come nearest first; `closest` excludes the element itself.
- Class matching is case-sensitive; attribute and tag names are not.
- Defaults: `max_depth` 512, everything else `false`.

All four bindings run a shared test fixture of 36 cases against the Rust results (parse, find, navigation, text), which is what keeps the core behaviors aligned.

## Differences to remember

| Topic | Difference |
|-------|------------|
| Attribute order | `attrs` and serialized attributes have no guaranteed order in any language |
| Python truthiness | A `Tag` without child elements is falsy; compare with `is None` |
| Python `from_file` | Takes `str` only; I/O errors are `ValueError`, not `OSError` |
| Python `attr()` | Missing: use `get` or `tag[name]` |
| JavaScript identity | `===` between two lookups of the same element is `false` |
| Node.js `compileSelector` | No such function: use `CompiledSelector.compile` |
| `parse_batch` config | Node.js takes one; Python and WebAssembly do not |
| Threads | Python and Node.js parse batches in parallel; WebAssembly is sequential |
| WebAssembly config | Consumed when passed to `new Soup`; create one per document |
| Selector error text | Python and Node.js prefix `Invalid CSS selector:`; Rust and WebAssembly say `invalid selector:` |
| Rust `Soup::parse` | Never fails (deep nesting gives an empty document); other languages raise |

## Only in some languages

| Capability | Available in |
|------------|--------------|
| Streaming parser, `explain`, `Filter`, hand-built documents, `HtmlSerializer` | Rust |
| `--explain`, interactive mode, URL fetching | CLI |
| Dict-like `tag["x"]`, iteration, `len()`, `==`, hashing | Python |
| File parsing | Rust, Python, Node.js |
| Parallel batches | Rust, Python, Node.js, CLI |

## What's Next

Moving from another library? The [migration guides](../migration/overview.md) map familiar calls onto this API.
