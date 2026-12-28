//! Acceptance tests for the criteria that live in manifests and workflow files:
//! #354, #356, #357, #358, #377, #389, #396, #397, #398, #399, #400, #401 and #424.

use std::path::PathBuf;

fn read(path: &str) -> String {
    let full = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n")
}

/// #389
#[test]
fn test_manifests_have_no_is_terminal() {
    for manifest in ["Cargo.toml", "crates/scrape-cli/Cargo.toml"] {
        assert!(!read(manifest).contains("is-terminal"), "{manifest}");
    }
}

/// #354
#[test]
fn test_node_packages_require_node_22() {
    let platforms = [
        "darwin-arm64",
        "darwin-x64",
        "linux-arm64-gnu",
        "linux-x64-gnu",
        "linux-x64-musl",
        "win32-x64-msvc",
    ]
    .map(|p| format!("crates/scrape-node/npm/{p}/package.json"));
    let roots =
        ["crates/scrape-node/package.json", "crates/scrape-wasm/package.json"].map(String::from);

    for manifest in roots.iter().chain(&platforms) {
        let text = read(manifest);
        assert!(text.contains(r#""node": ">=22""#), "{manifest}");
    }
}

/// #356
#[test]
fn test_pnpm_pins_are_on_12() {
    assert!(read(".config/mise/config.toml").contains("\npnpm = \"12"));
    assert!(!read(".github/workflows/release.yml").contains("version: 10."));
}

/// #357
#[test]
fn test_dependabot_updates_the_uv_lock() {
    let config = read(".github/dependabot.yml");

    assert!(config.contains(r#"package-ecosystem: "uv""#));
    assert!(!config.contains(r#"package-ecosystem: "pip""#));
}

/// #358
#[test]
fn test_lock_file_has_the_fixed_ureq() {
    let lock = read("Cargo.lock");

    assert!(!lock.contains("name = \"ureq\"\nversion = \"3.6.0\""));
}

/// #377
#[test]
fn test_lossy_batch_functions_are_gone() {
    let batch = read("crates/scrape-core/src/parallel/batch.rs");

    assert!(!batch.contains("pub fn parse_batch("));
    assert!(!batch.contains("pub fn parse_batch_owned("));
}

/// #397
#[test]
fn test_every_dependabot_entry_has_a_cooldown() {
    let config = read(".github/dependabot.yml");

    assert_eq!(config.matches("cooldown:").count(), config.matches("package-ecosystem:").count());
}

/// #398
#[test]
fn test_fuzz_package_is_its_own_workspace_with_all_features() {
    let manifest = read("fuzz/Cargo.toml");

    assert!(manifest.contains("[workspace]"));
    assert!(manifest.contains("\"full\""));
    assert!(manifest.matches("[[bin]]").count() >= 6, "fragment, streaming, round-trip, compiled");
}

/// #399
#[test]
fn test_unsafe_code_is_forbidden_and_the_reporting_link_exists() {
    for root in ["crates/scrape-core/src/lib.rs", "crates/scrape-cli/src/main.rs"] {
        assert!(read(root).contains("#![forbid(unsafe_code)]"), "{root}");
    }
    let policy = read(".github/SECURITY.md");
    assert!(policy.contains("https://github.com/bug-ops/scrape-rs/security/advisories/new"));
    assert!(policy.contains("scrape-cli"));
}

/// #396 and #401
#[test]
fn test_release_workflow_is_least_privilege() {
    let workflow = read(".github/workflows/release.yml");

    assert!(workflow.contains("\npermissions:\n  contents: read\n"));
    assert_eq!(
        workflow.matches("actions/checkout@").count(),
        workflow.matches("persist-credentials: false").count()
    );
    assert!(!workflow.contains("Swatinem/rust-cache"));
    assert!(!workflow.contains("TAG=\"${{"), "tag values go through `env:`");
}

/// #400
#[test]
fn test_release_archives_are_attested() {
    assert!(read(".github/workflows/release.yml").contains("actions/attest-build-provenance@"));
}

/// #424
#[test]
fn test_parser_side_tables_are_not_hashed() {
    assert!(!read("crates/scrape-core/src/parser/sink.rs").contains("HashMap<NodeId"));
}
