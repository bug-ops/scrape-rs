//! Acceptance tests for #365 in the CLI: `--separator` and `--strip`.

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

const HTML: &[u8] = b"<ul>\n <li> one <b>x</b></li>\n <li></li>\n</ul>";

#[test]
fn test_options_apply_to_text_output_of_every_file() {
    let dir = inputs(&[("a.html", HTML), ("b.html", HTML)]);

    let (code, stdout, _) = run(&dir, &["--separator", "|", "--strip", "ul", "a.html"], b"");
    assert_eq!((code, stdout.as_str()), (0, "one|x\n"));

    let (code, stdout, _) =
        run(&dir, &["--separator", "|", "--strip", "ul", "a.html", "b.html"], b"");
    assert_eq!((code, stdout.as_str()), (0, "a.html: one|x\nb.html: one|x\n"));
}

#[test]
fn test_options_apply_to_json_and_csv_output() {
    let dir = inputs(&[("a.html", HTML)]);
    for args in
        [&["-o", "json", "ul"][..], &["-o", "json", "-s", "t=ul"], &["-o", "csv", "-s", "t=ul"]]
    {
        let args = [&["--separator", "|", "--strip"][..], args, &["a.html"]].concat();
        let (code, stdout, stderr) = run(&dir, &args, b"");
        assert_eq!(code, 0, "{args:?}: {stderr}");
        assert!(stdout.contains("one|x"), "{args:?}: {stdout}");
    }
}

#[test]
fn test_options_are_rejected_where_no_text_is_printed() {
    for option in [&["--strip"][..], &["--separator", "|"]] {
        for other in [&["-a", "href", "a"][..], &["-o", "html", "a"]] {
            assert_usage_error(&[option, other, &["a.html"]].concat());
        }
    }
}
