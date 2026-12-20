//! Regression tests for #327 (template contents) and #331 (fragment depth limit).

use scrape_core::{Soup, SoupConfig};

#[test]
fn test_template_contents_are_serialized() {
    let soup = Soup::parse("<!DOCTYPE html><p>z</p><template>ab<i>c</i>d</template>").to_html();
    assert!(soup.contains("<template>ab<i>c</i>d</template>"), "{soup}");
}

#[test]
fn test_template_contents_stay_out_of_selectors_and_text() {
    let soup = Soup::parse("<p>z</p><template>ab<i>c</i>d</template>");
    assert!(soup.find("template i").unwrap().is_none());
    assert_eq!(soup.find("template").unwrap().unwrap().text(), "");
    assert_eq!(soup.find("template").unwrap().unwrap().inner_html(), "ab<i>c</i>d");
}

#[test]
fn test_nested_template_contents_are_kept() {
    let html = Soup::parse("<template><template><b>x</b></template>y</template>").to_html();
    assert!(html.contains("<template><template><b>x</b></template>y</template>"), "{html}");
}

#[test]
fn test_template_in_head_and_table_keeps_contents() {
    let head = Soup::parse("<head><template><meta charset=x></template></head>").to_html();
    assert!(head.contains("<template><meta charset=\"x\"></template>"), "{head}");
    let table = Soup::parse("<table><template><tr><td>1</td></tr></template></table>").to_html();
    assert!(table.contains("<template><tr><td>1</td></tr></template>"), "{table}");
}

fn nested_divs(n: usize) -> String {
    format!("{}{}", "<div>".repeat(n), "</div>".repeat(n))
}

#[test]
fn test_fragment_and_document_share_depth_limit() {
    let config = SoupConfig::default();
    let document = |n| Soup::parse_with_config(&nested_divs(n), config.clone()).is_ok();
    let limit = (1..=config.max_depth).rev().find(|&n| document(n)).unwrap();
    assert!(limit < config.max_depth);
    assert!(!document(limit + 1));
    for context in ["body", "html", "div", "section", "head"] {
        let fragment =
            |n| Soup::parse_fragment_with_config(&nested_divs(n), context, config.clone()).is_ok();
        assert!(fragment(limit), "{context}");
        assert!(!fragment(limit + 1), "{context}");
    }
}

#[test]
fn test_template_outer_html_keeps_attributes_and_contents() {
    let soup = Soup::parse("<template id=\"t\"><b>x</b>y</template>");
    let template = soup.find("template").unwrap().unwrap();
    assert_eq!(template.outer_html(), "<template id=\"t\"><b>x</b>y</template>");
}

#[test]
fn test_fragment_template_contents_are_serialized() {
    let soup = Soup::parse_fragment("<template><i>a</i>b</template>");
    assert_eq!(soup.to_html(), "<template><i>a</i>b</template>");
}
