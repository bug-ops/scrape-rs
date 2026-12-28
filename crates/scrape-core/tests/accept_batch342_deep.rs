//! Acceptance test for #388, alone in its binary: a stack overflow aborts the whole process.
//!
//! The issue uses 20,000 levels on 2 MiB; 3,000 levels on 256 KiB rule out recursion the same
//! way without the quadratic parse time of a debug build.

use scrape_core::{Soup, SoupConfig};

#[test]
fn test_serialize_deep_document_on_a_small_stack() {
    let worker = std::thread::Builder::new().stack_size(256 * 1024).spawn(|| {
        let source = "<div>".repeat(3_000) + "x";
        let config = SoupConfig::builder().max_depth(3_010).build();
        let soup = Soup::parse_with_config(&source, config).expect("parses");
        let root = soup.root().expect("root");
        let expected = "<div>".repeat(3_000) + "x" + &"</div>".repeat(3_000);

        assert!(soup.to_html().contains(&expected));
        assert!(root.inner_html().contains(&expected));
        assert!(root.outer_html().contains(&expected));
        assert_eq!(root.text(), "x");
        assert_eq!(soup.text(), "x");
    });

    worker.expect("spawn").join().expect("no panic");
}
