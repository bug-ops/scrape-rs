//! Acceptance tests for #275: `Tag::new` is public and total over node ids.

use scrape_core::{Soup, Tag};

#[test]
fn test_tag_new_out_of_range_id_yields_nothing() {
    let large = Soup::parse(&"<p>x</p>".repeat(50));
    let small = Soup::parse("<i></i>");
    let foreign = large.find_all("p").unwrap().last().unwrap().node_id();

    let tag = Tag::new(small.document(), foreign);

    assert_eq!(tag.name(), None);
    assert!(tag.parent().is_none());
    assert_eq!(tag.get("class"), None);
    assert!(!tag.has_class("x"));
    assert_eq!(tag.text(), "");
    assert_eq!(tag.inner_html(), "");
    assert_eq!(tag.outer_html(), "");
    assert_eq!(tag.children().count(), 0);
    assert_eq!(tag.text_nodes().count(), 0);
    assert!(tag.next_sibling().is_none());
    assert!(tag.prev_sibling().is_none());
}

#[test]
fn test_tag_new_with_own_id_is_the_same_element() {
    let soup = Soup::parse("<p class=\"a\">x</p>");
    let found = soup.find("p").unwrap().unwrap();

    let tag = Tag::new(soup.document(), found.node_id());

    assert_eq!(tag.name(), Some("p"));
    assert!(tag.has_class("a"));
}
