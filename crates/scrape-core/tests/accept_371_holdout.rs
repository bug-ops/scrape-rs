//! Holdout acceptance tests for #371.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use scrape_core::Soup;

fn ids(html: &str, selector: &str) -> Vec<String> {
    Soup::parse(html)
        .find_all(selector)
        .expect(selector)
        .iter()
        .map(|tag| tag.get("id").unwrap_or("?").to_owned())
        .collect()
}

#[test]
fn test_required_and_optional() {
    let html = "<input id=a required><input id=b type=hidden required><input id=c \
                type=submit><input id=d><select id=e required></select><textarea \
                id=f></textarea><div id=g required></div><input id=h type=checkbox required>";

    assert_eq!(ids(html, ":required"), ["a", "e", "h"]);
    assert_eq!(ids(html, ":optional"), ["b", "c", "d", "f"]);
}

#[test]
fn test_read_only_spares_editable_controls_and_editing_hosts() {
    let html = "<div id=w><input id=a><input id=b readonly><textarea id=c></textarea><textarea \
                id=d disabled></textarea><p id=e>x</p><div id=f contenteditable><p id=g>y</p><p \
                id=h contenteditable=false>z</p></div></div>";

    assert_eq!(ids(html, "#w :read-only"), ["b", "d", "e", "h"]);
}

#[test]
fn test_lang_ranges_and_lists() {
    let html = "<div lang=en-US><p id=a></p><p id=b lang=de-Latn-CH></p></div><p id=d lang=EN></p>";

    assert_eq!(ids(html, "p:lang('*-US')"), ["a"]);
    assert_eq!(ids(html, "p:lang(de-CH)"), ["b"]);
    assert_eq!(ids(html, "p:lang(de, en)"), ["a", "b", "d"]);
}

#[test]
fn test_form_states_apply_to_html_elements_only() {
    let html =
        "<svg><input id=x type=checkbox checked></input></svg><input id=y type=checkbox checked>";

    assert_eq!(ids(html, ":checked"), ["y"]);
}
