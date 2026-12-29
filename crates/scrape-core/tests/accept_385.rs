//! Acceptance tests for #385: one configuration type for the parser and `Soup`.

use std::path::PathBuf;

use scrape_core::{Html5everParser, Parser, SoupConfig};

#[test]
fn test_parser_takes_the_soup_config() {
    let config = SoupConfig::builder().max_depth(2).build();

    let result = Html5everParser.parse_with_config("<div><div><div><div>x", &config);

    assert!(result.is_err());
    Html5everParser.parse_with_config("<p>x", &SoupConfig::default()).expect("parse");
}

#[test]
fn test_parse_config_is_removed() {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in ["lib.rs", "parser/mod.rs", "soup.rs"] {
        let text = std::fs::read_to_string(src.join(file)).expect("source");
        assert!(!text.contains("ParseConfig"), "{file}");
    }
}
