#!/usr/bin/env bash
# Compile and run every Rust code sample in the book against the local scrape-core.
#
# `mdbook test` cannot pass `--extern` to rustdoc, so this script generates a throwaway crate
# that depends on scrape-core (all features) and attaches every chapter as the documentation of
# a module, then runs `cargo test --doc`. Hidden `# ` lines and `compile_fail`/`ignore` fence
# attributes behave exactly as in mdBook. Fences that are not Rust (bash, python, ...) are skipped.
#
# Usage: book/scripts/test-rust-samples.sh        (needs cargo; run it through `mise exec --` if needed)
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
src="$root/book/src"
work_dir="$(mktemp -d)"
trap 'rm -rf "$work_dir"' EXIT

mkdir -p "$work_dir/src"
cat > "$work_dir/Cargo.toml" <<TOML
[package]
name = "book-samples"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
scrape-core = { path = "$root/crates/scrape-core", features = ["full"] }

[workspace]
TOML
cp "$root/Cargo.lock" "$work_dir/Cargo.lock"

: > "$work_dir/src/lib.rs"
find "$src" -name '*.md' | sort | while IFS= read -r file; do
    rel="${file#"$src"/}"
    module="$(printf '%s' "${rel%.md}" | tr -c 'a-zA-Z0-9\n' '_')"
    printf '#[doc = include_str!("%s")]\npub mod %s {}\n' "$file" "$module" >> "$work_dir/src/lib.rs"
done

cd "$work_dir"
cargo test --doc
