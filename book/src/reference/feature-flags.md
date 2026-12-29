# Feature Flags

Cargo features let you pay only for what you use. This page lists every feature of `scrape-core` and `scrape-cli`, which features each language package turns on, and how to check what you have.

## scrape-core

All features are off by default: `default = []`.

| Feature | Enables | Pulls in |
|---------|---------|----------|
| `encoding` | `Soup::parse_bytes`, `DecodeOptions`, `EncodingReport`, `EncodingSource` | `encoding_rs` |
| `parallel` | `scrape_core::parallel::parse_batch_with_config`, and with `encoding` also `parse_batch_bytes` | `rayon`, `tracing` |
| `streaming` | `StreamingSoup`, `StreamSlot`, `StreamingConfig`, `StreamingElement`, `DetachedElement`, `ContentType` | `lol_html`, `encoding_rs` |
| `xml` | `Soup::parse_xml` | `quick-xml` |
| `full` | `encoding` + `parallel` + `streaming` + `xml` | all of the above |

```toml
[dependencies]
# the DOM parser and selectors only
scrape-core = "0.4"

# with batch parsing and streaming
scrape-core = { version = "0.4", features = ["parallel", "streaming"] }

# everything
scrape-core = { version = "0.4", features = ["full"] }
```

Without a feature, the matching items do not exist: `use scrape_core::parallel::parse_batch_with_config;` fails to compile unless `parallel` is on.

### Removed features

The `simd` feature and the `scrape_core::simd` byte-scanning module were removed. They did not speed up parsing or queries; remove the feature from your `Cargo.toml`, and use the [`memchr`](https://crates.io/crates/memchr) crate directly if you called the helpers.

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
| `fast-scrape` (Python) | `encoding`, `parallel`, `streaming`, `xml` |
| `@fast-scrape/node` | `encoding`, `parallel`, `streaming`, `xml` |
| `@fast-scrape/wasm` | `encoding`, `streaming`, `xml` (single-threaded) |

WebAssembly's `parseBatch` and `parseBatchBytes` are sequential.

## Check which features are active

Cargo can show the resolved feature set of your build:

```bash
cargo tree -e features -i scrape-core
```

## Minimum Rust version

All features require Rust 1.100 or later (edition 2024).
