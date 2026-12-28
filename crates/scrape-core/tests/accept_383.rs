//! Acceptance tests for #383: unused public items are gone and the builder type is nameable.

use std::path::PathBuf;

use scrape_core::{SoupConfig, SoupConfigBuilder};

fn source(path: &str) -> String {
    let full = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn test_soup_config_builder_is_nameable_from_the_crate_root() {
    let builder: SoupConfigBuilder = SoupConfig::builder().max_depth(7);

    assert_eq!(builder.build().max_depth, 7);
}

#[test]
fn test_unused_public_items_are_removed() {
    for (file, item) in [
        ("error.rs", "NotFound"),
        ("error.rs", "not_found"),
        ("error.rs", "AttributeNotFound"),
        ("parser/error.rs", "EncodingError"),
        ("query/explain.rs", "UseIdSelector"),
        ("query/explain.rs", "PreferChildCombinator"),
        ("dom/node.rs", "as_element_name"),
    ] {
        assert!(!source(file).contains(item), "{item} is still in {file}");
    }
    assert!(!PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/dom/node_type.rs").exists());
}
