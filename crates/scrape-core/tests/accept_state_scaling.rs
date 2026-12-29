//! `:lang()` and editability look up each ancestor once, however many attributes it has.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{fmt::Write, sync::mpsc, thread, time::Duration};

use scrape_core::Soup;

const PARAGRAPHS: usize = 32_000;
const LIMIT: Duration = Duration::from_secs(10);

/// Repeated `<html>` tags merge their attributes onto one element; `last` comes after them all.
fn page(last: &str) -> String {
    let mut html = String::new();
    for tag in 0..100 {
        html.push_str("<html");
        for attribute in 0..1000 {
            write!(html, " a{tag}-{attribute}").expect("write");
        }
        html.push('>');
    }
    write!(html, "<html {last}><body>{}", "<p></p>".repeat(PARAGRAPHS)).expect("write");
    html
}

fn count_in_time(html: String, selector: &'static str) -> usize {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let soup = Soup::parse(&html);
        let _ = sender.send(soup.find_all(selector).expect("selector").len());
    });
    receiver.recv_timeout(LIMIT).unwrap_or_else(|_| panic!("{selector}: over {LIMIT:?}"))
}

#[test]
fn test_find_all_lang_with_many_ancestor_attributes_is_linear() {
    assert_eq!(count_in_time(page("lang=en"), "p:lang(en)"), PARAGRAPHS);
}
