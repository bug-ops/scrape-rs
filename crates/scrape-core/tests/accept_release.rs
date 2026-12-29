//! Acceptance tests for the release files: #366, #367, #436, #437 and the WASM size budget.

use std::path::PathBuf;

fn path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(relative)
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(path(relative))
        .unwrap_or_else(|e| panic!("{relative}: {e}"))
        .replace("\r\n", "\n")
}

/// #437
#[test]
fn test_every_npm_publish_passes_a_tag_computed_from_the_version() {
    let workflow = read(".github/workflows/release.yml");
    let script = read("scripts/npm-publish-once.sh");
    let publishes: Vec<&str> = workflow
        .lines()
        .chain(script.lines())
        .map(str::trim)
        .filter(|line| !line.starts_with('#') && line.contains("npm publish"))
        .collect();

    assert_ne!(publishes.len(), 0);
    for line in publishes {
        assert!(line.contains("--tag \"$NPM_TAG\""), "{line}");
    }
    assert!(workflow.contains("NPM_TAG: ${{ needs.validate.outputs.npm_tag }}"));
    assert!(workflow.contains("prerelease"));
}

/// #436
#[test]
fn test_contributing_describes_trusted_publishing_and_no_dry_run() {
    let text = read("CONTRIBUTING.md");

    for stale in ["NPM_TOKEN", "CARGO_REGISTRY_TOKEN", "dry_run", "gh workflow run release.yml"] {
        assert!(!text.contains(stale), "{stale}");
    }
    assert!(text.to_lowercase().contains("trusted publishing"));
}

/// #366
#[test]
fn test_wheels_workflow_builds_musllinux_and_windows_arm64() {
    let wheels = read(".github/workflows/python-wheels.yml");

    for needle in [
        "workflow_call",
        "pull_request",
        "contents: read",
        "musllinux_1_2",
        "aarch64-unknown-linux-musl",
        "x86_64-unknown-linux-musl",
        "aarch64-pc-windows-msvc",
        "windows-11-arm",
    ] {
        assert!(wheels.contains(needle), "{needle}");
    }
    assert!(!wheels.contains("id-token"));
    assert!(!wheels.contains("continue-on-error"));
    assert!(
        read(".github/workflows/release.yml").contains("./.github/workflows/python-wheels.yml")
    );
    let check = read("scripts/check-release-files.sh");
    for tag in ["musllinux_1_2_x86_64", "musllinux_1_2_aarch64", "win_arm64"] {
        assert!(check.contains(tag), "{tag}");
    }
}

/// #367
#[test]
fn test_node_package_publishes_the_two_new_platforms() {
    let manifest = read("crates/scrape-node/package.json");
    for needle in [
        "aarch64-unknown-linux-musl",
        "aarch64-pc-windows-msvc",
        "@fast-scrape/node-linux-arm64-musl",
        "@fast-scrape/node-win32-arm64-msvc",
    ] {
        assert!(manifest.contains(needle), "{needle}");
    }
    for platform in ["linux-arm64-musl", "win32-arm64-msvc"] {
        assert!(path(&format!("crates/scrape-node/npm/{platform}/package.json")).exists());
    }
    for file in [".github/workflows/release.yml", "deny.toml"] {
        let text = read(file);
        assert!(text.contains("aarch64-unknown-linux-musl"), "{file}");
        assert!(text.contains("aarch64-pc-windows-msvc"), "{file}");
    }
}

/// User decision D1
#[test]
fn test_wasm_size_budget_is_1408_kib() {
    for file in [".github/workflows/release.yml", "crates/scrape-wasm/scripts/analyze-size.sh"] {
        assert!(read(file).contains("1441792"), "{file}");
    }
}
