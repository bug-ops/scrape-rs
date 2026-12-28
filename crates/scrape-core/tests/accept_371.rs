//! Acceptance tests for #371: form-state pseudo-classes and `:lang()`.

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

const FORM: &str = "<form><input id=c1 type=checkbox checked><input id=c2 type=CHECKBOX><input \
                    id=r1 type=radio checked><input id=t1 type=text checked><select><option id=o1 \
                    selected>a</option><option id=o2>b</option></select></form>";

const DISABLED: &str = "<button id=b1 disabled></button><button id=b2></button><fieldset id=f1 \
                        disabled><legend><input id=i1></legend><legend><input \
                        id=i2></legend><input id=i3><fieldset id=f2></fieldset></fieldset><select \
                        id=s1><optgroup id=g1 disabled><option id=o1></option></optgroup><option \
                        id=o2 disabled></option></select><div id=d1 disabled></div>";

const LANG: &str = "<div lang=en-US><p id=a>x</p><p id=b lang=de>y</p><p id=c \
                    lang=''>z</p></div><p id=d lang=EN>w</p>";

#[test]
fn test_checked_and_selected() {
    assert_eq!(ids(FORM, ":checked"), ["c1", "r1", "o1"]);
    assert_eq!(ids(FORM, "input:checked"), ["c1", "r1"]);
    assert_eq!(ids(FORM, ":selected"), ["o1"]);
}

#[test]
fn test_disabled_and_enabled_follow_fieldset_and_optgroup() {
    assert_eq!(ids(DISABLED, ":disabled"), ["b1", "f1", "i2", "i3", "f2", "g1", "o1", "o2"]);
    assert_eq!(ids(DISABLED, ":enabled"), ["b2", "i1", "s1"]);
}

#[test]
fn test_lang_uses_the_nearest_lang_attribute_without_case() {
    assert_eq!(ids(LANG, "p:lang(en)"), ["a", "d"]);
    assert_eq!(ids(LANG, "p:lang(de)"), ["b"]);
}
