//! Holdout acceptance tests (CLI): #379, #380, #403, #407, #408.

#![expect(clippy::unwrap_used, reason = "test helpers fail by panicking")]

use std::{fs, time::Duration};

use assert_cmd::Command;
#[cfg(feature = "url")]
use predicates::prelude::*;
use tempfile::TempDir;

fn scrape(dir: &TempDir) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scrape"));
    cmd.current_dir(dir.path()).env_remove("RUST_LOG").timeout(Duration::from_secs(30));
    cmd
}

fn dir() -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.html"), "<h1>A</h1><a>n</a>").unwrap();
    fs::write(dir.path().join("b.html"), "<p>b</p>").unwrap();
    dir
}

#[test]
fn test_select_duplicate_name_with_equal_selectors_exits_4() {
    scrape(&dir()).args(["-s", "x=h1", "-s", "y=a", "-s", "x=h1", "a.html"]).assert().code(4);
}

#[test]
fn test_select_order_of_three_names() {
    scrape(&dir())
        .args(["-o", "csv", "-s", "z=h1", "-s", "a=a", "-s", "m=h1", "a.html"])
        .assert()
        .success()
        .stdout("z,a,m\nA,n,A\n");
}

#[test]
fn test_json_empty_result_of_one_file_with_file_name() {
    let output = scrape(&dir()).args(["-o", "json", "-H", "h1", "b.html"]).output().unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(doc["results"], serde_json::json!([]));
    assert!(doc["file"].as_str().unwrap().ends_with("b.html"));
}

#[test]
fn test_attribute_missing_in_named_json_is_null() {
    let output =
        scrape(&dir()).args(["-o", "json", "-a", "href", "-s", "l=a", "a.html"]).output().unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(doc["l"][0]["text"].is_null(), "{doc}");
}

#[test]
fn test_interactive_load_over_max_depth_exits_2() {
    let dir = dir();
    fs::write(dir.path().join("deep.html"), "<div>".repeat(600)).unwrap();

    scrape(&dir).args(["-i", "deep.html"]).write_stdin("div\n").assert().code(2);
}

#[cfg(feature = "url")]
#[test]
fn test_interactive_accepts_timeout_and_loads() {
    scrape(&dir())
        .args(["-i", "b.html", "--timeout", "5"])
        .write_stdin("p\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("[1] <p> b"));
}
