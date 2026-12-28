//! Holdout acceptance tests for #362.

use scrape_core::{Soup, SoupConfig};

#[test]
fn test_fragment_lines_count_from_the_fragment_start() {
    let config = SoupConfig::builder().strict_mode(true).build();

    let error = Soup::parse_fragment_with_config("<div>\n</span></div>", "body", config)
        .expect_err("error");

    assert_eq!(error.line(), Some(2), "{error:?}");
}
