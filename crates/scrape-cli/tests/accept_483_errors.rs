//! Telling failures apart with `--error-format json`, and hints for unsupported idioms (#483).

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

mod common;

use common::{Run, run_page};
use serde_json::Value;

/// The single error object a failed run prints.
#[track_caller]
fn error_of(run: &Run, code: i32, kind: &str) -> Value {
    assert_eq!((run.code, run.out.as_str()), (code, ""), "{}", run.err);
    assert_eq!(run.err.lines().count(), 1, "{}", run.err);
    let error: Value = serde_json::from_str(&run.err).expect("json");
    assert_eq!(error["kind"], kind, "{error}");
    assert!(error["message"].as_str().is_some_and(|m| !m.is_empty()), "{error}");
    error
}

fn json_run(html: &str, args: &[&str]) -> Run {
    run_page(html, &[&["--error-format", "json"], args].concat())
}

#[test]
fn test_error_format_json_reports_an_invalid_selector_with_its_column() {
    let error = error_of(&json_run("", &["a["]), 2, "selector");

    assert!(error["column"].is_u64(), "{error}");
}

#[test]
fn test_error_format_json_names_the_unreadable_file() {
    let error = error_of(&json_run("", &["p", "missing.html"]), 2, "input");

    assert_eq!(error["file"], "missing.html");
}

#[test]
fn test_error_format_json_reports_a_passed_parse_limit() {
    error_of(&json_run(&"<div>".repeat(600), &["p"]), 2, "limit");
}

#[cfg(feature = "url")]
#[test]
fn test_error_format_json_reports_a_failed_fetch_without_the_url() {
    let run = json_run("", &["-u", "http://127.0.0.1:1/private-path", "p"]);

    error_of(&run, 2, "fetch");
    assert!(!run.err.contains("private-path"), "{}", run.err);
}

#[test]
fn test_error_format_json_covers_usage_errors_of_both_exit_codes() {
    // The flag counts even after the argument that is refused.
    error_of(&run_page("", &["--no-such-flag", "p", "--error-format", "json"]), 2, "usage");
    error_of(&json_run("", &["-s", "noequals"]), 4, "usage");
}

#[test]
fn test_unsupported_idioms_name_their_replacement() {
    for (selector, mention) in [
        ("a::attr(href)", "-a href"),
        ("p:contains(\"x\")", ":-scrape-contains("),
        ("//div", "XPath"),
    ] {
        let run = run_page("", &[selector]);

        assert_eq!(run.code, 2, "{}", run.err);
        assert!(run.err.contains(mention), "{selector}: {}", run.err);
    }
}
