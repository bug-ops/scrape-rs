# fast-scrape

[![CI](https://img.shields.io/github/actions/workflow/status/bug-ops/scrape-rs/ci.yml?branch=main&label=CI)](https://github.com/bug-ops/scrape-rs/actions)
[![codecov](https://codecov.io/gh/bug-ops/scrape-rs/graph/badge.svg?token=6MQTONGT95)](https://codecov.io/gh/bug-ops/scrape-rs)
[![Crates.io](https://img.shields.io/crates/v/scrape-core)](https://crates.io/crates/scrape-core)
[![PyPI](https://img.shields.io/pypi/v/fast-scrape)](https://pypi.org/project/fast-scrape)
[![npm](https://img.shields.io/npm/v/@fast-scrape/node)](https://www.npmjs.com/package/@fast-scrape/node)
[![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue)](LICENSE-MIT)

High-performance HTML parsing for Rust, Python, Node.js, and browsers.

```
pip install fast-scrape          # Python
npm install @fast-scrape/node    # Node.js
npm install @fast-scrape/wasm    # Browser/WASM
cargo add scrape-core            # Rust library
cargo install scrape-cli         # CLI tool
```

## Quick start

<details open>
<summary><strong>Python</strong></summary>

Requires Python 3.11 or later.

```python
from scrape_rs import Soup

soup = Soup("<html><body><div class='content'>Hello</div></body></html>")

div = soup.find("div")
print(div.text)  # Hello

for el in soup.select("div.content"):
    print(el.inner_html)
```

</details>

<details>
<summary><strong>Node.js</strong></summary>

```javascript
import { Soup } from '@fast-scrape/node';

const soup = new Soup("<html><body><div class='content'>Hello</div></body></html>");

const div = soup.find("div");
console.log(div.text);  // Hello

for (const el of soup.select("div.content")) {
    console.log(el.innerHTML);
}
```

</details>

<details>
<summary><strong>Rust</strong></summary>

```rust
use scrape_core::Soup;

let soup = Soup::parse("<html><body><div class='content'>Hello</div></body></html>");

let div = soup.find("div").unwrap().unwrap();
println!("{}", div.text());  // Hello

for el in soup.select("div.content").unwrap() {
    println!("{}", el.inner_html());
}
```

> [!IMPORTANT]
> Requires Rust 1.100 or later.

</details>

<details>
<summary><strong>Browser (WASM)</strong></summary>

```javascript
import init, { Soup } from '@fast-scrape/wasm';

await init();

const soup = new Soup("<html><body><div class='content'>Hello</div></body></html>");
console.log(soup.find("div").text);  // Hello
```

</details>

<details>
<summary><strong>CLI</strong></summary>

```bash
# Extract text from HTML file
scrape 'h1' page.html

# Extract from URL via curl
curl -s example.com | scrape 'title'

# Output as JSON (each match has text, attrs, and html)
scrape -o json 'a[href]' page.html
```

An [agent skill](skills/scrape-cli/SKILL.md) teaches AI coding agents to use `scrape`. In Claude Code:

```text
/plugin marketplace add bug-ops/scrape-rs
/plugin install scrape-cli@scrape-rs
```

With other agents, `gh skill install bug-ops/scrape-rs scrape-cli` or `npx skills add bug-ops/scrape-rs`. An installed skill makes the tool known, not preferred: to prefer it, add a line such as "Extract data from HTML with `scrape`" to your `AGENTS.md` or `CLAUDE.md`.

</details>

## Performance

Speed and memory use depend on your hardware and documents, so no figures are given here. The repository has benchmarks: run `cargo bench -p scrape-core --bench comparison` to measure on yours. See the [performance guide](https://bug-ops.github.io/scrape-rs/advanced/performance.html) for tuning.

## Features

- **Batch processing** — Parses multiple documents in parallel (Rayon work-stealing)
- **Streaming parser** — Reads and rewrites HTML in chunks without building a DOM, in every binding; `scrape --stream` prints attribute values
- **Selectors** — `:has()`, `:is()`, `:where()`, `:nth-child(n of S)`, form states, `:lang()`, and `:-scrape-contains("text")`
- **Any encoding** — Parse bytes and let the parser detect the encoding, as a browser does
- **XML** — Read feeds and sitemaps with names kept as written
- **Limits for untrusted input** — Nesting depth, attributes per tag and parser-created nodes are bounded
- **Cross-platform** — Rust, Python, Node.js, and browsers
- **Consistent API** — Same interface everywhere with compile-time type safety
- **Memory-safe** — Pure Rust core, zero unsafe code
- **Type-safe queries** — Compile-time lifecycle enforcement via typestate pattern (Building → Queryable → Sealed)
- **Trait abstractions** — HtmlSerializer trait and ElementFilter iterators

<details>
<summary><strong>Rust feature flags</strong></summary>

```toml
[dependencies]
scrape-core = { version = "0.4", features = ["encoding", "parallel"] }
```

| Feature | Description | Default |
|---------|-------------|---------|
| `encoding` | `Soup::parse_bytes`: parsing of bytes in any encoding | No |
| `parallel` | Parallel batch processing via Rayon | No |
| `streaming` | Streaming parser that processes HTML in chunks without building a DOM | No |
| `xml` | `Soup::parse_xml` for feeds, sitemaps and other XML | No |
| `full` | Enable all features | No |

> [!NOTE]
> Python and Node.js bindings enable `encoding`, `parallel`, `streaming`, and `xml`; the WASM bindings enable `encoding`, `streaming`, and `xml`.

</details>

## Architecture

```mermaid
graph TD
    Core[scrape-core<br><i>Pure Rust • Parallel</i>]

    Core --> CLI[scrape-cli<br><i>CLI tool</i>]
    Core --> Python[fast-scrape<br><i>PyO3</i>]
    Core --> Node["@fast-scrape/node<br><i>napi-rs</i>"]
    Core --> WASM["@fast-scrape/wasm<br><i>wasm-bindgen</i>"]
```

### Built on Servo and Cloudflare

The core is powered by battle-tested libraries:

**Parsing & Selection (Servo browser engine):**
- [html5ever](https://crates.io/crates/html5ever) — Spec-compliant HTML5 parser
- [selectors](https://crates.io/crates/selectors) — CSS selector matching engine
- [cssparser](https://crates.io/crates/cssparser) — CSS parser

**Streaming Parser (Cloudflare):**
- [lol_html](https://github.com/cloudflare/lol_html) — High-performance streaming HTML parser with an event-driven API

<details>
<summary><strong>Project structure</strong></summary>

```
crates/
├── scrape-core/    # Pure Rust library
├── scrape-cli/     # Command-line tool
├── scrape-py/      # Python bindings (PyO3)
├── scrape-node/    # Node.js bindings (napi-rs)
└── scrape-wasm/    # WASM bindings (wasm-bindgen)
```

</details>

## Documentation

- [User guide](https://bug-ops.github.io/scrape-rs/) — installation, tutorials, per-language guides and reference
- [Upgrading from 0.3 to 0.4](https://bug-ops.github.io/scrape-rs/migration/upgrading-to-0.4.html) — breaking changes and what to change
- [Changelog](CHANGELOG.md)

## Contributing

Contributions welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

Build and check tasks run through [mise](https://mise.jdx.dev): install the pinned tools once with `mise install`, then run `mise run ci` for every CI check, or a single task such as `mise run test:rust`.

## License

MIT OR Apache-2.0
