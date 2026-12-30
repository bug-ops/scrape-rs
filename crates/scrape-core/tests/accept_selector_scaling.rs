//! `:has()` and `of S` take time proportional to the number of elements.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{sync::mpsc, thread, time::Duration};

use scrape_core::Soup;

const SIBLINGS: usize = 30_000;

/// Far above what a linear walk needs, far below what a quadratic one needs.
const LIMIT: Duration = Duration::from_secs(10);

/// The number of matches of `selector` in `html`, which has to be found within [`LIMIT`].
fn count_in_time(html: String, selector: &'static str) -> usize {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let soup = Soup::parse(&html);
        let _ = sender.send(soup.find_all(selector).expect("selector").len());
    });
    receiver.recv_timeout(LIMIT).unwrap_or_else(|_| panic!("{selector}: over {LIMIT:?}"))
}

fn siblings() -> String {
    format!("<div><h1></h1>{}<p><a></a></p><h1></h1></div>", "<p></p>".repeat(SIBLINGS))
}

#[test]
fn test_find_all_sibling_combinator_inside_of_s_is_linear() {
    assert_eq!(count_in_time(siblings(), "p:nth-child(2 of h1 ~ p)"), 1);
}

#[test]
fn test_find_all_has_next_to_a_combinator_is_linear() {
    assert_eq!(count_in_time(siblings(), ":is(h1 ~ p):has(a)"), 1);
}

#[test]
fn test_find_all_sibling_has_is_linear() {
    assert_eq!(count_in_time(siblings(), "p:has(~ h1)"), SIBLINGS + 1);
}
