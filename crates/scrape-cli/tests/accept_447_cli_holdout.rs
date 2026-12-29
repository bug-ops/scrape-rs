//! Holdout acceptance tests for the CLI part of the #447 batch.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{fs, time::Duration};

use assert_cmd::Command;
use tempfile::TempDir;

fn scrape(dir: &TempDir) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scrape"));
    cmd.current_dir(dir.path()).env_remove("RUST_LOG").timeout(Duration::from_secs(30));
    cmd
}

fn inputs(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    for (name, content) in files {
        fs::write(dir.path().join(name), content).expect("write");
    }
    dir
}

#[test]
fn test_xml_flag_conflicts_with_stream_explain_and_encoding() {
    let dir = inputs(&[("s.xml", "<r/>")]);
    for args in [
        &["--xml", "--stream", "-a", "k", "r", "s.xml"][..],
        &["--xml", "--explain", "r"],
        &["--xml", "--encoding", "auto", "r", "s.xml"],
    ] {
        scrape(&dir)
            .args(args)
            .assert()
            .code(2)
            .stderr(predicates::str::contains("cannot be used with"));
    }
}

#[test]
fn test_parallel_short_flag_oversized_value_exits_2() {
    let dir = inputs(&[("a.html", "<h1>x</h1>")]);
    scrape(&dir).args(["-j", "100000", "h1", "a.html", "a.html"]).assert().code(2);
}

#[test]
fn test_interactive_collapses_whitespace_before_truncating() {
    let html = format!("<p>a{}b</p>", " \n".repeat(100));
    let dir = inputs(&[("a.html", &html)]);
    let output = scrape(&dir).args(["-i", "a.html"]).write_stdin("p\n").output().expect("spawn");
    assert!(String::from_utf8_lossy(&output.stdout).contains("[1] <p> a b\n"));
}
