//! Acceptance tests for #432: the void element rule applies to the HTML namespace only.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use scrape_core::Soup;

fn outer(html: &str, selector: &str) -> String {
    Soup::parse(html).find(selector).expect("selector").expect("match").outer_html()
}

#[test]
fn test_svg_elements_named_like_void_elements_keep_their_children() {
    for name in ["link", "source", "track", "input"] {
        let html = format!("<svg><{name}>x</{name}></svg>");
        assert_eq!(outer(&html, "svg"), html);
    }
}

#[test]
fn test_mathml_element_named_like_a_void_element_keeps_its_children() {
    let html = "<math><source>&lt;img&gt;</source></math>";
    assert_eq!(outer(html, "math"), html);
}

#[test]
fn test_html_void_elements_have_no_end_tag_next_to_svg() {
    assert_eq!(
        outer("<div><input><svg><input>y</input></svg><br></div>", "div"),
        "<div><input><svg><input>y</input></svg><br></div>"
    );
}
