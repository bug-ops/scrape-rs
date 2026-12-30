//! Holdout: the plugin and marketplace manifests of the agent skill (#480).

#![cfg(unix)]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{fs, path::Path};

use serde_json::Value;

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn json(path: &str) -> Value {
    let text = fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect(path)
}

#[test]
fn test_skill_manifests_carry_the_version_and_the_single_entry() {
    let plugin = json("skills/scrape-cli/.claude-plugin/plugin.json");
    assert_eq!(plugin["version"], env!("CARGO_PKG_VERSION"));

    let market = json(".claude-plugin/marketplace.json");
    let plugins = market["plugins"].as_array().expect("plugins");
    assert_eq!(plugins.len(), 1);
    assert_eq!(plugins[0]["source"], "./skills/scrape-cli");

    for reference in ["selectors", "output-formats", "fetching-and-safety"] {
        let path = root().join(format!("skills/scrape-cli/references/{reference}.md"));
        assert!(path.is_file(), "{reference}");
    }
}
