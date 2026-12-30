//! Holdout: further `:has()` and `of S` shapes stay linear.

use std::{sync::mpsc, thread, time::Duration};

use scrape_core::Soup;

const SIBLINGS: usize = 30_000;
const LIMIT: Duration = Duration::from_secs(10);

#[test]
fn test_find_all_positional_filter_next_to_a_combinator_is_linear() {
    let html = format!("<div><h1></h1>{}</div>", "<p></p>".repeat(SIBLINGS));
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let soup = Soup::parse(&html);
        let count = |selector| soup.find_all(selector).expect("selector").len();
        let _ = sender.send([
            count("p:is(h1 ~ p):nth-child(1 of p)"),
            count("p:nth-last-child(1 of h1 + p ~ p)"),
            count("h1:has(~ p)"),
        ]);
    });

    assert_eq!(receiver.recv_timeout(LIMIT).expect("within the limit"), [1, 1, 1]);
}
