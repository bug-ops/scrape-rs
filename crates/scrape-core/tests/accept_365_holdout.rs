//! Holdout acceptance tests for #365.

use scrape_core::{Soup, SoupConfig, TextOptions};

#[test]
fn test_comments_never_split_or_add_a_piece() {
    for include_comments in [false, true] {
        let config = SoupConfig::builder().include_comments(include_comments).build();
        let soup = Soup::parse_with_config("<div><p>a</p>b<!--c-->d<!--e--></div>", config)
            .expect("parse");

        assert_eq!(soup.text_with(&TextOptions::new().separator("|")), "a|bd");
    }
}

#[test]
fn test_unicode_whitespace_is_stripped_and_empty_pieces_are_skipped() {
    let soup = Soup::parse("<p><b>\u{a0}a\u{a0}</b><i>\u{3000}</i><u>b</u></p>");

    assert_eq!(soup.text_with(&TextOptions::new().separator("/").strip(true)), "a/b");
}

#[test]
fn test_nothing_left_after_strip_is_empty() {
    let config = SoupConfig::builder().preserve_whitespace(true).build();
    let soup = Soup::parse_with_config("<p> <b>  </b> </p>", config).expect("parse");

    assert_eq!(soup.text_with(&TextOptions::new().separator("|").strip(true)), "");
}
