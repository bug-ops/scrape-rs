//! Acceptance tests for #269: a fragment root is finalized before indexing.

use scrape_core::Soup;

#[test]
fn test_parse_fragment_single_element_is_root_and_indexed() {
    let soup = Soup::parse_fragment("<div id=\"only\" class=\"c\"><span>x</span></div>");

    let root = soup.root().unwrap();
    assert_eq!(root.name(), Some("div"));
    let by_id = soup.find("#only").unwrap().unwrap();
    assert_eq!(by_id.node_id(), root.node_id());
    let by_class = soup.find_all(".c").unwrap();
    assert_eq!(by_class.len(), 1);
    assert_eq!(by_class[0].node_id(), root.node_id());
}
