//! Text inside a CDATA section of SVG or `MathML` is never counted as a tag (#475).

use scrape_core::{Soup, SoupConfig};

fn parses(html: &str) -> bool {
    Soup::parse_with_config(html, SoupConfig::default()).is_ok()
}

#[test]
fn test_parse_with_config_accepts_nul_in_svg_cdata_and_keeps_the_limit_after_it() {
    let words = " a".repeat(3000);

    assert!(parses(&format!("<svg><![CDATA[\0<p{words}]]></svg>")));
    assert!(!parses(&format!("<svg><![CDATA[\0]]><g{words}></g></svg>")));
    // In HTML content this is a bogus comment that ends at the first `>`.
    assert!(!parses(&format!("<![CDATA[\0><p{words}>")));
}
