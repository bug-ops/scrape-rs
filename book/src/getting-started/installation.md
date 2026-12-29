# Installation

Pick the package for the language you work in. Each section ends with a one-line check that proves the install works, so you know the next chapter will run.

## Rust

scrape-core needs Rust 1.100 or later (edition 2024).

```bash
cargo add scrape-core
```

Optional capabilities are Cargo features, all off by default:

```toml
[dependencies]
scrape-core = { version = "0.4", features = ["encoding", "parallel", "streaming"] }
```

| Feature | Adds |
|---------|------|
| `parallel` | `scrape_core::parallel::parse_batch*` for multi-core batch parsing |
| `streaming` | `StreamingSoup`, a callback-based parser that builds no DOM |
| `encoding` | `Soup::parse_bytes`, parsing of bytes in any encoding |
| `xml` | `Soup::parse_xml` for feeds, sitemaps and other XML |
| `full` | All of the above |

See [Feature Flags](../reference/feature-flags.md) for details.

**Check it works.** Put this in `src/main.rs` and run `cargo run`:

```rust
use scrape_core::Soup;

fn main() {
    let soup = Soup::parse("<h1>Hello</h1>");
    println!("{}", soup.title().unwrap_or_default());
    println!("{}", soup.text());
}
```

This prints an empty line (the document has no `<title>`) and then `Hello`.

## Command-line tool

The `scrape` binary extracts data from HTML files, standard input, or URLs.

```bash
cargo install scrape-cli
```

Prebuilt archives for Linux (x86_64, aarch64), macOS (x86_64, aarch64), and Windows (x86_64) are attached to every [GitHub release](https://github.com/bug-ops/scrape-rs/releases). Unpack the archive and put `scrape` on your `PATH`. The Linux binaries need glibc 2.28 or later.

To check that an archive was built by this repository's release workflow, use the [GitHub CLI](https://cli.github.com):

```bash
gh attestation verify scrape-linux-x86_64.tar.gz --repo bug-ops/scrape-rs
```

**Check it works:**

```bash
echo '<h1>Hello</h1>' | scrape h1
# Hello
```

## Python

Python 3.11 or later, including free-threaded 3.15t. Wheels exist for Linux (x86_64 and aarch64, glibc and musl), macOS (x86_64, aarch64), and Windows (x86_64, arm64).

```bash
pip install fast-scrape
```

The package name on PyPI is `fast-scrape`; you import it as `scrape_rs`:

```bash
python -c "from scrape_rs import Soup; print(Soup('<h1>Hello</h1>').find('h1').text)"
# Hello
```

## Node.js

Node.js 22 or later is declared in `package.json`; the project's CI tests Node.js 22, 24, and 26. Native binaries ship for Linux (x86_64 and aarch64, glibc and musl), macOS (x86_64, aarch64), and Windows (x86_64, arm64). TypeScript types are included.

```bash
npm install @fast-scrape/node
```

```bash
node -e "const { Soup } = require('@fast-scrape/node'); console.log(new Soup('<h1>Hello</h1>').find('h1').text)"
# Hello
```

The package works with both `require` and `import`.

## WebAssembly

`@fast-scrape/wasm` runs in browsers, Deno, and edge runtimes. It is an ES module only, and you call `init()` once before anything else.

```bash
npm install @fast-scrape/wasm
```

```html
<script type="module">
  import init, { Soup } from './node_modules/@fast-scrape/wasm/pkg/scrape_wasm.js';

  await init();
  console.log(new Soup('<h1>Hello</h1>').find('h1').text); // Hello
</script>
```

With a bundler, import from the package name (`import init, { Soup } from '@fast-scrape/wasm'`). Bundler setup and browser notes are in the [WebAssembly guide](../bindings/wasm.md).

## Building from source

If no prebuilt package exists for your platform, clone the repository and use [mise](https://mise.jdx.dev), which pins every tool version:

```bash
git clone https://github.com/bug-ops/scrape-rs.git
cd scrape-rs
mise install
mise run py:build      # Python: builds the extension with maturin
mise run node:build    # Node.js: builds the native addon
mise run wasm:build    # WebAssembly: builds the web package
```

## Troubleshooting

- **`rustc` is too old.** Run `rustup update`. The minimum is 1.100.
- **`pip` finds no matching distribution.** Check `python --version`; Python 3.10 and older are not supported since 0.3.0.
- **`Cannot find module` for a `.node` file.** Your platform has no prebuilt binary. Check `node -p "process.platform + '-' + process.arch"` against the list above, or build from source.
- **WASM: calls fail right after import.** Call `await init()` once before you construct a `Soup`.

More answers are in [FAQ and Troubleshooting](../reference/faq.md).

## What's Next

Run your first query in [Quick Start](quick-start.md).
