//! Acceptance tests for the security properties of manifests and workflow files:
//! #357, #396, #397, #399, #400 and #401.

use std::path::PathBuf;

fn read(path: &str) -> String {
    let full = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n")
}

/// #357
#[test]
fn test_dependabot_updates_the_uv_lock() {
    let config = read(".github/dependabot.yml");

    assert!(config.contains(r#"package-ecosystem: "uv""#));
    assert!(!config.contains(r#"package-ecosystem: "pip""#));
}

/// #397
#[test]
fn test_every_dependabot_entry_has_a_cooldown() {
    let config = read(".github/dependabot.yml");

    assert_eq!(config.matches("cooldown:").count(), config.matches("package-ecosystem:").count());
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
