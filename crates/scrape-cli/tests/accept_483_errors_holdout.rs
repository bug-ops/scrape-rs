//! Holdout: hints in structured errors, quiet runs and the text format (#483).

mod common;

use common::run_page;
use serde_json::Value;

#[test]
fn test_error_format_json_carries_the_hint_and_quiet_silences_it() {
    let loud = run_page("", &["--error-format", "json", "p::text"]);
    let error: Value = serde_json::from_str(&loud.err).expect("json");
    assert_eq!(error["kind"], "selector");
    assert!(error["hint"].is_string(), "{error}");

    let quiet = run_page("", &["--error-format", "json", "-q", "p::text"]);
    assert_eq!((quiet.code, quiet.err.as_str()), (2, ""));
}

#[test]
fn test_error_format_text_is_the_default_text() {
    let chosen = run_page("", &["--error-format", "text", "a["]);
    let default = run_page("", &["a["]);

    assert_eq!((chosen.code, chosen.err), (2, default.err));
}
