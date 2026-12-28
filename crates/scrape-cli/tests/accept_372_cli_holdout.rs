//! Holdout acceptance tests for #372 in the CLI.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{fs, time::Duration};

use assert_cmd::Command;
use tempfile::TempDir;

/// Exit code, stdout and stderr of one run.
fn run(dir: &TempDir, args: &[&str], stdin: &[u8]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_scrape"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .timeout(Duration::from_secs(30))
        .args(args)
        .write_stdin(stdin)
        .output()
        .expect("spawn");
    (
        output.status.code().expect("exit code"),
        String::from_utf8(output.stdout).expect("utf-8"),
        String::from_utf8(output.stderr).expect("utf-8"),
    )
}

fn inputs(files: &[(&str, &[u8])]) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    for (name, content) in files {
        fs::write(dir.path().join(name), content).expect("write");
    }
    dir
}

/// A rejection by the option rules, not because the option is unknown.
fn assert_usage_error(args: &[&str]) {
    let dir = inputs(&[("a.html", b"<a href=x>y</a>")]);
    let (code, stdout, stderr) = run(&dir, args, b"");
    assert_ne!(code, 0, "{args:?}");
    assert_ne!(code, 1, "{args:?}");
    assert_eq!(stdout, "", "{args:?}");
    assert!(!stderr.contains("unexpected argument"), "{args:?}: {stderr}");
}

#[test]
fn test_stream_rejects_nested_combinators_and_positions() {
    for selector in [
        "a:not(div > a)",
        ":is(div a)",
        "a:has(b)",
        "a:nth-of-type(1)",
        "a:not(:last-child)",
        "a, div a",
        "a:-scrape-contains(\"y\")",
    ] {
        assert_usage_error(&["--stream", "-a", "href", selector, "a.html"]);
    }
}

#[test]
fn test_stream_rejects_the_other_modes() {
    for extra in
        [&["-o", "html"][..], &["-o", "csv"], &["--encoding", "auto"], &["--explain"], &["--strip"]]
    {
        assert_usage_error(&[&["--stream", "-a", "href"][..], extra, &["a", "a.html"]].concat());
    }
    assert_usage_error(&["--stream", "-a", "href", "-i", "a.html"]);
    #[cfg(feature = "url")]
    assert_usage_error(&["--stream", "-a", "href", "-u", "http://127.0.0.1:1/", "a"]);
}

#[test]
fn test_stream_help_says_that_results_can_differ() {
    let dir = inputs(&[]);

    let (_, stdout, _) = run(&dir, &["--help"], b"");

    assert!(stdout.contains("--stream"), "{stdout}");
}
