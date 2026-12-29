//! Acceptance tests for #382: the `simd` module, feature and `memchr` dependency are gone.

use std::path::PathBuf;

fn path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(relative)
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(path(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

#[test]
fn test_simd_module_and_bench_are_removed() {
    assert!(!path("crates/scrape-core/src/simd").exists());
    assert!(!path("crates/scrape-core/benches/simd.rs").exists());
}

#[test]
fn test_no_manifest_names_the_simd_feature_or_memchr() {
    for manifest in [
        "Cargo.toml",
        "crates/scrape-core/Cargo.toml",
        "crates/scrape-cli/Cargo.toml",
        "crates/scrape-py/Cargo.toml",
        "crates/scrape-node/Cargo.toml",
        "crates/scrape-wasm/Cargo.toml",
    ] {
        let text = read(manifest);
        assert!(!text.contains("\"simd\""), "{manifest}");
        assert!(!text.lines().any(|line| line.starts_with("simd =")), "{manifest}");
        assert!(!text.lines().any(|line| line.starts_with("memchr")), "{manifest}");
    }
}
