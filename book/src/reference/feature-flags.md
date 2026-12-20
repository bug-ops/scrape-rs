# Feature Flags

Cargo features let you pay only for what you use. This page lists every feature of `scrape-core` and `scrape-cli`, which features each language package turns on, and how to check what you have.

## scrape-core

All features are off by default: `default = []`.

| Feature | Enables | Pulls in |
|---------|---------|----------|
| `parallel` | `scrape_core::parallel::{parse_batch, parse_batch_owned, parse_batch_with_config}` | `rayon`, `tracing` |
| `streaming` | `StreamingSoup`, `StreamingConfig`, `StreamingElement`, `ContentType` | `lol_html` |
| `simd` | `scrape_core::simd` byte-scanning helpers (no effect on parsing or queries) | none (`memchr` is always present) |
| `full` | `streaming` + `simd` + `parallel` | all of the above |

```toml
[dependencies]
# the DOM parser and selectors only
scrape-core = "0.3"

# with batch parsing and streaming
scrape-core = { version = "0.3", features = ["parallel", "streaming"] }

# everything
scrape-core = { version = "0.3", features = ["full"] }
```

Without a feature, the matching items do not exist: `use scrape_core::parallel::parse_batch;` fails to compile unless `parallel` is on.

### Removed features

The `mmap` feature (memory-mapped file parsing) was removed in 0.3.0. Read the file yourself and pass the text to `Soup::parse`, or use `Soup::from_file`.

## scrape-cli

| Feature | Default | Enables |
|---------|---------|---------|
| `url` | yes | `--url`, `--timeout`, and `:url` in the interactive mode (HTTPS through `rustls`) |

The CLI always builds `scrape-core` with `full`. To drop network support:

```bash
cargo install scrape-cli --no-default-features
```

## What each language package enables

| Package | Features of `scrape-core` |
|---------|---------------------------|
| `scrape-cli` | `full` |
| `fast-scrape` (Python) | `parallel`, `simd` |
| `@fast-scrape/node` | `parallel`, `simd` |
| `@fast-scrape/wasm` | none (single-threaded, no streaming) |

The streaming parser is therefore a Rust-only capability, and WebAssembly's `parseBatch` is sequential.

## Check which features are active

Cargo can show the resolved feature set of your build:

```bash
cargo tree -e features -i scrape-core
```

## Minimum Rust version

All features require Rust 1.100 or later (edition 2024).
