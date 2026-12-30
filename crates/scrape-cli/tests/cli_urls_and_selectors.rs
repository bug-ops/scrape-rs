//! Edge cases of the bases of `--absolute-urls` and of the selector errors of `--each`.

mod common;

use common::run_page;
#[cfg(feature = "url")]
use common::{assert_prints, assert_refused};

#[test]
fn test_an_invalid_each_or_field_selector_is_a_selector_error_with_its_column() {
    for (each, field) in [("a[", "x=a"), ("a", "x=a["), ("a", "x=a[@href")] {
        let run = run_page(
            "<a>x</a>",
            &["--error-format", "json", "--each", each, "-ojson", "-s", field],
        );

        assert_eq!((run.code, run.out.as_str()), (2, ""), "{each} {field}");
        assert!(run.err.starts_with(r#"{"kind":"selector","#), "{}", run.err);
        assert!(run.err.contains(r#""column":2"#), "{}", run.err);
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_attributes_are_resolved_however_their_name_is_written() {
    let page = "<a HREF=x.html>x</a>";
    let flags = ["--absolute-urls", "--base-url", "http://h/d/i"];

    assert_prints(page, &[&flags[..], &["-a", "HREF", "a"]].concat(), "http://h/d/x.html\n");
    assert_prints(
        page,
        &[&flags[..], &["--each", "a", "-ocsv", "-s", "u=@HREF", "-s", "v=@href"]].concat(),
        "u,v\nhttp://h/d/x.html,http://h/d/x.html\n",
    );
}

#[cfg(feature = "url")]
#[test]
fn test_a_base_element_is_resolved_against_the_address_and_not_itself() {
    let page = "<base href=rel/><a href=x>x</a>";
    let flags = ["--absolute-urls", "--base-url", "http://h/z/"];

    assert_prints(page, &[&flags[..], &["-a", "href", "base"]].concat(), "http://h/z/rel/\n");
    assert_prints(page, &[&flags[..], &["-a", "href", "a"]].concat(), "http://h/z/rel/x\n");
}

#[cfg(feature = "url")]
#[test]
fn test_a_base_in_foreign_content_is_ignored() {
    assert_prints(
        "<svg><base href=http://other/></base></svg><a href=x>x</a>",
        &["--absolute-urls", "--base-url", "http://h/", "-a", "href", "a"],
        "http://h/x\n",
    );
}

#[cfg(feature = "url")]
#[test]
fn test_an_overlong_base_is_not_repeated_in_every_link() {
    let page = format!("<base href=http://h/{}/><a href=x>x</a>", "a".repeat(9000));

    assert_prints(&page, &["--absolute-urls", "-a", "href", "a"], "x\n");
}

#[cfg(feature = "url")]
#[test]
fn test_absolute_urls_need_an_output_that_holds_the_attribute() {
    let base = ["--absolute-urls", "--base-url", "http://h/"];

    for args in [
        &["-a", "href", "-ohtml", "a"][..],
        &["-a", "href", "-ojson", "--json-keys", "html", "a"][..],
    ] {
        assert_refused(&[&base[..], args].concat(), 2, "--absolute-urls");
    }
    assert_prints(
        "<a href=x>x</a>",
        &[&base[..], &["-a", "href", "-ojson", "--json-keys", "text", "a"]].concat(),
        "[{\"text\":\"http://h/x\"}]\n",
    );
}

#[cfg(feature = "url")]
#[test]
fn test_a_base_url_that_cannot_be_a_base_is_refused_without_being_repeated() {
    for base in ["relative/secret", "data:,secret", "mailto:secret@h"] {
        let run =
            run_page("<a href=x>x</a>", &["--absolute-urls", "--base-url", base, "-ahref", "a"]);

        assert_eq!((run.code, run.out.as_str()), (2, ""), "{base}");
        assert!(run.err.contains("--base-url needs an absolute URL"), "{}", run.err);
        assert!(!run.err.contains("secret"), "{}", run.err);
    }
}
