//! Holdout: `MathML` CDATA and a CDATA section that is never closed (#475).

use scrape_core::{Soup, SoupConfig};

#[test]
fn test_parse_with_config_accepts_nul_in_mathml_and_unclosed_cdata() {
    let words = " a".repeat(3000);

    for html in [
        format!("<math><![CDATA[\0<p{words}]]></math>"),
        format!("<svg><![CDATA[x\0y<p{words}"),
        format!("<svg><![CDATA[\0]] ><p{words}]]></svg>"),
    ] {
        assert!(Soup::parse_with_config(&html, SoupConfig::default()).is_ok(), "{html:.20}");
    }
}
