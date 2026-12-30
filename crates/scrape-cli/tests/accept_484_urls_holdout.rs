//! Holdout: what `--absolute-urls` leaves alone, and where else it applies (#484).

#![cfg(feature = "url")]

mod common;

use common::assert_prints;

#[test]
fn test_absolute_urls_without_a_base_keeps_the_value() {
    assert_prints("<a href=x>1</a>", &["--absolute-urls", "-a", "href", "a"], "x\n");
}

#[test]
fn test_absolute_urls_applies_to_json_and_records_and_hides_user_info() {
    let html = "<p><img src=i.png srcset=\"a 1x\"></p>";
    let base = "https://user:pw@example.com/d/";

    assert_prints(
        html,
        &["--absolute-urls", "--base-url", base, "-o", "json", "--json-keys", "attrs", "img"],
        "[{\"attrs\":{\"src\":\"https://example.com/d/i.png\",\"srcset\":\"a 1x\"}}]\n",
    );
    assert_prints(
        html,
        &["--absolute-urls", "--base-url", base, "--each", "p", "-o", "csv", "-s", "i=img@src"],
        "i\nhttps://example.com/d/i.png\n",
    );
}
