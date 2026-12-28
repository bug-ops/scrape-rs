//! Acceptance tests for #372 in the CLI: `--stream`.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::Stdio,
    sync::mpsc,
    thread,
    time::Duration,
};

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

/// Runs `scrape --stream -a id SELECTOR` on stdin.
fn stream(selector: &str, html: &str) -> (i32, String) {
    let dir = inputs(&[]);
    let (code, stdout, stderr) = run(&dir, &["--stream", "-a", "id", selector], html.as_bytes());
    assert!(!stderr.contains("unexpected argument"), "{stderr}");
    (code, stdout)
}

#[test]
fn test_stream_prints_decoded_attribute_values() {
    let dir = inputs(&[("a.html", b"<a href='/?a=1&amp;b=2'>x</a><a>y</a><a href=z>")]);

    let (code, stdout, _) = run(&dir, &["--stream", "-a", "href", "a", "a.html"], b"");

    assert_eq!((code, stdout.as_str()), (0, "/?a=1&b=2\nz\n"));
}

#[test]
fn test_stream_accepts_compound_selectors_and_exits_1_without_a_match() {
    let html = "<a id=i class=x href=h>1</a><a id=j href=h>2</a>";

    for (selector, expected) in
        [("a", "i\nj\n"), ("a.x", "i\n"), ("#j", "j\n"), ("a[href]:not(.x)", "j\n")]
    {
        assert_eq!(stream(selector, html), (0, expected.to_owned()), "{selector}");
    }
    assert_eq!(stream("p", html), (1, String::new()));
}

#[test]
fn test_stream_writes_matches_before_the_input_ends() {
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_scrape"))
        .args(["--stream", "-a", "href", "a"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = send.send(line);
    });

    let _ = stdin.write_all(b"<a href=first>x</a><p>more follows");
    let line = receive.recv_timeout(Duration::from_secs(20));
    let _ = child.kill();
    let _ = child.wait();

    assert_eq!(line.expect("a match before end of input"), "first\n");
}

#[test]
fn test_stream_rejects_selectors_that_need_the_tree() {
    for selector in ["div a", "div > a", "a + a", "a ~ a", "a:first-child", "a:nth-child(2)"] {
        assert_usage_error(&["--stream", "-a", "href", selector, "a.html"]);
    }
}

#[test]
fn test_stream_needs_attribute_and_plain_text_output() {
    assert_usage_error(&["--stream", "a", "a.html"]);
    for extra in [&["--first"][..], &["-o", "json"], &["-s", "l=a"]] {
        assert_usage_error(&[&["--stream", "-a", "href"][..], extra, &["a", "a.html"]].concat());
    }
}
