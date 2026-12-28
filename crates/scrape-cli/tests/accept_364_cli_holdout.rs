//! Holdout acceptance tests for #364 in the CLI.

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
fn test_encoding_is_rejected_with_url_and_interactive() {
    #[cfg(feature = "url")]
    assert_usage_error(&["--encoding", "auto", "-u", "http://127.0.0.1:1/", "a"]);
    assert_usage_error(&["--encoding", "auto", "-i", "a.html"]);
}

#[test]
fn test_encoding_applies_to_every_file() {
    let dir = inputs(&[("a.html", b"<p>caf\xe9"), ("b.html", "<p>é".as_bytes())]);

    let (code, stdout, stderr) = run(&dir, &["--encoding", "auto", "p", "a.html", "b.html"], b"");

    assert_eq!((code, stdout.as_str()), (0, "a.html: café\nb.html: é\n"), "{stderr}");
}
