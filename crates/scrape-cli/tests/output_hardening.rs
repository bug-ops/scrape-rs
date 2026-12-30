//! Output of the binary into a pipe: matches are written one at a time and bytes stay unchanged.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{fs, time::Duration};

use assert_cmd::Command;
use tempfile::TempDir;

const FILES: [(&str, &str); 3] = [
    ("a.html", "<div>a<div>b</div></div>"),
    ("b.html", "<p>none</p>"),
    ("c.html", "<div title=\"&#27;]0;t&#7;&#127;\">c&#13;&#27;[2J\u{9b}</div>"),
];

fn inputs() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    for (name, html) in FILES {
        fs::write(dir.path().join(name), html).expect("write");
    }
    dir
}

/// Runs in `dir` with stdout and stderr piped and returns the exit code and both.
fn run(dir: &TempDir, args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_scrape"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .timeout(Duration::from_secs(30))
        .args(args)
        .output()
        .expect("spawn");
    let text = |bytes| String::from_utf8(bytes).expect("utf-8");
    (output.status.code().expect("exit code"), text(output.stdout), text(output.stderr))
}

#[test]
fn test_nested_matches_of_several_files_keep_their_order_and_bytes() {
    let dir = inputs();
    let cases: [(&[&str], &str); 4] = [
        (
            &["-c", "always", "div"],
            "\x1b[35ma.html\x1b[0m: ab\n\x1b[35ma.html\x1b[0m: b\n\x1b[35mc.html\x1b[0m: \
             c\\r\x1b[2J\u{9b}\n",
        ),
        (
            &["-o", "html", "div"],
            "<!-- a.html -->\n<div>a<div>b</div></div>\n<!-- a.html -->\n<div>b</div>\n<!-- \
             c.html -->\n<div title=\"\x1b]0;t\x07\x7f\">c\r\x1b[2J\u{9b}</div>\n",
        ),
        (
            &["-o", "json", "div"],
            concat!(
                r#"{"file":"a.html","results":["#,
                r#"{"attrs":{},"html":"<div>a<div>b</div></div>","text":"ab"},"#,
                r#"{"attrs":{},"html":"<div>b</div>","text":"b"}]}"#,
                "\n",
                r#"{"file":"b.html","results":[]}"#,
                "\n",
                r#"{"file":"c.html","results":[{"attrs":{"title":"\u001b]0;t\u0007"#,
                "\x7f",
                r#""},"html":"<div title=\"\u001b]0;t\u0007"#,
                "\x7f",
                r#"\">c\r\u001b[2J"#,
                "\u{9b}",
                r#"</div>","text":"c\r\u001b[2J"#,
                "\u{9b}",
                r#""}]}"#,
                "\n",
            ),
        ),
        (
            &["-o", "csv", "-s", "d=div", "-s", "t=div[title]"],
            "file,d,t\na.html,ab,\na.html,b,\nc.html,\"c\r\x1b[2J\u{9b}\",\"c\r\x1b[2J\u{9b}\"\n",
        ),
    ];

    for (args, expected) in cases {
        for threads in ["1", "4"] {
            let files = FILES.map(|(name, _)| name);
            let (code, out, _) = run(&dir, &[&["-j", threads][..], args, &files].concat());

            assert_eq!((code, out.as_str()), (0, expected), "{args:?} -j {threads}");
        }
    }
}

#[test]
fn test_an_attribute_sets_the_status_without_being_rendered_first() {
    let dir = inputs();

    assert_eq!(run(&dir, &["-a", "title", "div", "a.html"]).0, 1);
    let (code, out, _) = run(&dir, &["-a", "title", "div", "c.html"]);
    assert_eq!((code, out.as_str()), (0, "\x1b]0;t\x07\x7f\n"));
}

#[test]
fn test_a_diagnostic_into_a_pipe_is_unchanged() {
    let dir = inputs();

    let (code, _, err) = run(&dir, &["div", "a.html", "no\x1b.html"]);

    assert_eq!(code, 2);
    assert!(err.starts_with("no\x1b.html: "), "{err:?}");
}

#[test]
fn test_a_usage_error_into_a_pipe_keeps_the_argument_bytes() {
    let dir = inputs();

    let (code, out, err) = run(&dir, &["--x\x1b]0;t\x07", "div", "a.html"]);

    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("unexpected argument '--x\x1b]0;t\x07'"), "{err:?}");
}

#[test]
fn test_output_too_large_to_hold_keeps_order_header_and_bytes() {
    let dir = TempDir::new().expect("tempdir");
    let text = "x".repeat(100_000);
    // 100 nested matches of 100 kB each are over what a worker holds.
    let nested = format!("{}{text}{}", "<div>".repeat(100), "</div>".repeat(100));
    fs::write(dir.path().join("big.html"), nested).expect("write");
    fs::write(dir.path().join("small.html"), "<div>s</div>").expect("write");

    let files = ["missing.html", "big.html", "small.html", "big.html"];
    let big = format!("big.html,{text}\n").repeat(100);
    let expected = format!("file,d\n{big}small.html,s\n{big}");
    for threads in ["1", "4"] {
        let (code, out, _) =
            run(&dir, &[&["-j", threads, "-o", "csv", "-s", "d=div"][..], &files].concat());

        assert_eq!(code, 2);
        assert!(out == expected, "-j {threads}: {} bytes of {}", out.len(), expected.len());
    }
}
