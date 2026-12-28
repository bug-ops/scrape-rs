//! Acceptance tests for #433: navigation iterators borrow the document, not the `Tag`.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use scrape_core::{Soup, Tag};

const HTML: &str = "<div><ul><li id=a></li><li id=b><i></i></li><li id=c></li></ul></div>";

fn tag<'a>(soup: &'a Soup, selector: &str) -> Tag<'a> {
    soup.find(selector).expect("selector").expect("match")
}

#[test]
fn test_navigation_iterators_outlive_their_tag() {
    fn all(soup: &Soup) -> [Box<dyn Iterator<Item = Tag<'_>> + '_>; 7] {
        [
            Box::new(tag(soup, "ul").children()),
            Box::new(tag(soup, "ul").descendants()),
            Box::new(tag(soup, "i").parents()),
            Box::new(tag(soup, "i").ancestors()),
            Box::new(tag(soup, "#a").next_siblings()),
            Box::new(tag(soup, "#c").prev_siblings()),
            Box::new(tag(soup, "#b").siblings()),
        ]
    }
    let soup = Soup::parse(HTML);

    let counts = all(&soup).map(Iterator::count);

    assert_eq!(counts, [3, 4, 5, 5, 2, 2, 2]);
}
