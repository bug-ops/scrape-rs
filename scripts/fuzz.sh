#!/usr/bin/env bash
#
# Run every fuzz target for FUZZ_SECONDS seconds each (default 30).
# Needs the nightly toolchain and cargo-fuzz.
# With CI set, the fuzzer output is withheld: it can show the input of an unfixed defect.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

seconds="${FUZZ_SECONDS:-30}"
targets="$(cargo +nightly fuzz list)"
# Build first, so that build errors stay visible.
cargo +nightly fuzz build

log="$(mktemp)"
trap 'rm -f "$log"' EXIT

run_target() {
    cargo +nightly fuzz run "$1" "fuzz/corpus/$1" "fuzz/seeds/$1" -- \
        -max_total_time="$seconds" -timeout=20 -rss_limit_mb=2048
}

for target in $targets; do
    echo "== $target"
    # New inputs go to the first directory; the committed seeds are only read.
    mkdir -p "fuzz/corpus/$target"
    if [[ -z "${CI:-}" ]]; then
        run_target "$target"
    elif ! run_target "$target" >"$log" 2>&1; then
        echo "::error::fuzz target $target failed. Reproduce locally: cargo +nightly fuzz run $target"
        exit 1
    fi
done
