//! Layout and frontmatter of the agent skill (#480).

#![cfg(unix)]

use std::{fs, path::Path};

fn read(path: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path);
    fs::read_to_string(&file).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn test_skill_frontmatter_matches_the_workspace_version_and_grants_no_tools() {
    let skill = read("skills/scrape-cli/SKILL.md");
    let frontmatter = skill.split("---").nth(1).expect("frontmatter");

    for line in ["name: scrape-cli", "license: MIT OR Apache-2.0", "description:", "compatibility:"]
    {
        assert!(frontmatter.contains(line), "{line}");
    }
    assert!(frontmatter.contains(env!("CARGO_PKG_VERSION")), "metadata.version");
    assert!(!frontmatter.contains("allowed-tools"));
    assert!(skill.lines().count() < 200);
}
