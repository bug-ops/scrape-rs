//! Acceptance tests for #426: node ids have a niche.

use scrape_core::NodeId;

#[test]
fn test_optional_node_id_is_four_bytes() {
    assert_eq!(size_of::<NodeId>(), 4);
    assert_eq!(size_of::<Option<NodeId>>(), 4);
}
