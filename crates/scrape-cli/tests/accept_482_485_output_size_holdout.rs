//! Holdout: the new output options combined with each other (#482, #485).

mod common;

use common::{assert_prints, assert_refused};

#[test]
fn test_exclude_changes_json_text_but_not_html() {
    assert_prints(
        "<p>a<i>b</i></p><p>c</p>",
        &["-o", "json", "--exclude", "i", "--limit", "1", "--json-keys", "html,text", "p"],
        "[{\"html\":\"<p>a<i>b</i></p>\",\"text\":\"a\"}]\n",
    );
}

#[test]
fn test_exclude_and_limit_refuse_modes_without_a_document() {
    assert_prints(
        "<p> a <i>x</i> <b>b</b></p>",
        &["--exclude", "i", "--strip", "--separator", "|", "p"],
        "a|b\n",
    );
    assert_refused(&["--limit", "2", "--stream", "-a", "href", "a"], 2, "--limit");
    assert_refused(&["--exclude", "b", "-o", "html", "a"], 2, "--exclude");
}
