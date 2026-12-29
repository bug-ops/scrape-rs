//! Acceptance tests for #419, #421, #423, #443, #448, #450 and `--xml` (#373) in the CLI.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{fs, time::Duration};

use assert_cmd::Command;
use predicates::prelude::*;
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

#[cfg(feature = "url")]
#[test]
fn test_url_with_files_exits_2_in_every_form() {
    let dir = inputs(&[("a.html", "<h1>x</h1>")]);
    let url = "http://127.0.0.1:9";
    for args in [
        &["-u", url, "h1", "a.html"][..],
        &["-u", url, "-s", "t=h1", "a.html"],
        &["-i", "a.html", "--url", url],
    ] {
        scrape(&dir).args(args).write_stdin("").assert().code(2);
    }
}

#[test]
fn test_other_validation_errors_keep_exit_4() {
    let dir = inputs(&[("a.html", "<h1>x</h1>")]);
    scrape(&dir).args(["-s", "foo", "a.html"]).assert().code(4);
}

#[test]
fn test_explain_rejects_encoding() {
    let dir = inputs(&[]);
    scrape(&dir)
        .args(["--encoding", "auto", "--explain", "p"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn test_parallel_above_limit_or_negative_exits_2_and_names_option() {
    let dir = inputs(&[("a.html", "<h1>x</h1>")]);
    for value in ["--parallel=1025", "--parallel=-1"] {
        scrape(&dir)
            .args([value, "h1", "a.html", "a.html"])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("--parallel"));
    }
}

#[test]
fn test_parallel_zero_and_1024_are_accepted() {
    let dir = inputs(&[("a.html", "<h1>x</h1>")]);
    for value in ["0", "1024"] {
        scrape(&dir).args(["-j", value, "h1", "a.html", "a.html"]).assert().success();
    }
}

#[test]
fn test_interactive_lists_one_line_per_match_with_collapsed_whitespace() {
    let dir = inputs(&[("a.html", "<p>  spaced\n   text  </p><p></p>")]);
    scrape(&dir)
        .args(["-i", "a.html"])
        .write_stdin("p\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("[1] <p> spaced text\n[2] <p> \n"));
}

#[test]
fn test_stream_ignores_meta_charset_like_normal_mode() {
    let dir = inputs(&[("a.html", "<meta charset=windows-1251><a href=\"caf\u{e9}\">x</a>")]);
    for args in [&["-a", "href", "a", "a.html"][..], &["--stream", "-a", "href", "a", "a.html"]] {
        scrape(&dir).args(args).assert().success().stdout("caf\u{e9}\n");
    }
}

#[test]
fn test_stream_attribute_selector_compares_decoded_value() {
    let dir = inputs(&[("a.html", r#"<a title="A &amp; B" href="/h">x</a>"#)]);
    scrape(&dir)
        .args(["--stream", "-a", "href", r#"a[title="A & B"]"#, "a.html"])
        .assert()
        .success()
        .stdout("/h\n");
}

const SITEMAP: &str = "<?xml version=\"1.0\"?><urlset><url><Loc>http://e/</Loc></url></urlset>";

#[test]
fn test_xml_flag_reads_files_and_stdin() {
    let dir = inputs(&[("s.xml", SITEMAP)]);
    scrape(&dir).args(["--xml", "Loc", "s.xml"]).assert().success().stdout("http://e/\n");
    scrape(&dir)
        .args(["--xml", "-o", "html", "Loc"])
        .write_stdin(SITEMAP)
        .assert()
        .success()
        .stdout(predicate::str::contains("<Loc>http://e/</Loc>"));
}

#[test]
fn test_xml_flag_works_in_interactive_mode() {
    let dir = inputs(&[("s.xml", SITEMAP)]);
    scrape(&dir)
        .args(["--xml", "-i", "s.xml"])
        .write_stdin("loc\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("[1] <Loc> http://e/"));
}
