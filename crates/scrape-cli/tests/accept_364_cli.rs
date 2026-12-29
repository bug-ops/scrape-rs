//! Acceptance tests for #364 in the CLI: `--encoding`.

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

const CYRILLIC: &[u8] = b"<meta charset=\"windows-1251\"><h1>\xcf\xf0\xe8\xe2\xe5\xf2</h1>";

#[test]
fn test_auto_decodes_files_and_stdin() {
    let dir = inputs(&[("ru.html", CYRILLIC)]);

    for (args, stdin) in [
        (&["--encoding", "auto", "h1", "ru.html"][..], &b""[..]),
        (&["--encoding", "auto", "h1"], CYRILLIC),
        (&["--encoding", "windows-1251", "h1"], b"<h1>\xcf\xf0\xe8\xe2\xe5\xf2</h1>"),
    ] {
        let (code, stdout, stderr) = run(&dir, args, stdin);
        assert_eq!((code, stdout.as_str()), (0, "Привет\n"), "{args:?}: {stderr}");
        assert_eq!(stderr, "", "silent without RUST_LOG");
    }

    let (code, stdout, _) = run(&dir, &["h1", "ru.html"], b"");
    assert_eq!((code, stdout.as_str()), (2, ""), "no detection without the flag");
}

#[test]
fn test_used_encoding_is_logged_to_stderr_only() {
    let dir = inputs(&[("ru.html", CYRILLIC)]);

    let output = Command::new(env!("CARGO_BIN_EXE_scrape"))
        .current_dir(dir.path())
        .env("RUST_LOG", "trace")
        .args(["--encoding", "auto", "h1", "ru.html"])
        .output()
        .expect("spawn");

    assert_eq!(String::from_utf8_lossy(&output.stdout), "Привет\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("windows-1251"), "{stderr}");
}
