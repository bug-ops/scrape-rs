//! Running the binary on files of a temporary directory.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{fs, time::Duration};

use assert_cmd::Command;
use tempfile::TempDir;

// Each test target uses only a part of the helpers.
const _: () = {
    let _ = (run_page, assert_prints, assert_refused);
};

/// Exit code, stdout and stderr of one run.
pub struct Run {
    pub code: i32,
    pub out: String,
    pub err: String,
}

/// A temporary directory holding the given files.
pub fn dir(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    for (name, content) in files {
        fs::write(dir.path().join(name), content).expect("write");
    }
    dir
}

/// Runs `scrape` in `dir` with `stdin` and piped output.
pub fn run_stdin(dir: &TempDir, args: &[&str], stdin: &str) -> Run {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scrape"));
    for var in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY", "RUST_LOG"] {
        command.env_remove(var).env_remove(var.to_ascii_lowercase());
    }
    let output = command
        .current_dir(dir.path())
        .timeout(Duration::from_secs(30))
        .args(args)
        .write_stdin(stdin)
        .output()
        .expect("spawn");
    Run {
        code: output.status.code().expect("exit code"),
        out: String::from_utf8(output.stdout).expect("utf-8"),
        err: String::from_utf8(output.stderr).expect("utf-8"),
    }
}

/// Runs `scrape` on `html` given as stdin.
pub fn run_page(html: &str, args: &[&str]) -> Run {
    run_stdin(&dir(&[]), args, html)
}

/// Asserts a successful run and its exact stdout.
#[track_caller]
pub fn assert_prints(html: &str, args: &[&str], expected: &str) {
    let run = run_page(html, args);
    assert_eq!((run.code, run.out.as_str()), (0, expected), "{args:?}: {}", run.err);
}

/// Asserts that the run is refused with `code`, naming `mention` on stderr.
#[track_caller]
pub fn assert_refused(args: &[&str], code: i32, mention: &str) {
    let run = run_page("<a href=x>x</a>", args);
    assert_eq!((run.code, run.out.as_str()), (code, ""), "{args:?}: {}", run.err);
    assert!(run.err.contains(mention), "{args:?}: {}", run.err);
    assert!(!run.err.contains("unexpected argument"), "{args:?}: {}", run.err);
}
