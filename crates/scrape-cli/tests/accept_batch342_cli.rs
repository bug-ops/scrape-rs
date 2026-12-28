//! Acceptance tests for #351, #379, #380, #403, #407, #408 and #425 in the CLI.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{fs, process::Stdio, time::Duration};
#[cfg(feature = "url")]
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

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
    for (name, html) in files {
        fs::write(dir.path().join(name), html).expect("write");
    }
    dir
}

fn page() -> TempDir {
    inputs(&[
        ("a.html", "<h1>T1</h1><a href=x>L1</a><a href=y>L2</a>"),
        ("b.html", "<h1>T2</h1>"),
        ("none.html", "<p>x</p>"),
    ])
}

/// Runs to completion and returns the exit code and stdout.
fn run(dir: &TempDir, args: &[&str]) -> (i32, String) {
    let output = scrape(dir).args(args).write_stdin("").output().expect("spawn");
    let stdout = String::from_utf8(output.stdout).expect("utf-8");
    (output.status.code().expect("exit code"), stdout)
}

#[test]
fn test_select_duplicate_name_exits_4() {
    let dir = page();

    scrape(&dir).args(["-s", "x=h1", "-s", "x=a", "a.html"]).assert().code(4).stdout("");
}

#[test]
fn test_select_without_equals_exits_4() {
    let dir = page();

    scrape(&dir).args(["-s", "foo", "a.html"]).assert().code(4).stdout("");
}

#[test]
fn test_select_keeps_the_requested_order_in_every_format() {
    let dir = page();
    let select = ["-s", "title=h1", "-s", "link=a"];

    for format in ["csv", "text", "html", "json"] {
        let (code, out) = run(&dir, &[&select[..], &["-o", format, "a.html"]].concat());

        assert_eq!(code, 0, "{format}");
        let title = out.find("title").expect("title");
        let link = out.find("link").expect("link");
        assert!(title < link, "{format}: {out}");
    }
}

#[test]
fn test_json_without_match_prints_one_document_per_input() {
    let dir = page();

    assert_eq!(run(&dir, &["-o", "json", "h1", "none.html"]), (1, "[]\n".into()));

    let (code, out) =
        run(&dir, &["-o", "json", "--no-filename", "h2", "a.html", "none.html", "b.html"]);
    assert_eq!((code, out.as_str()), (1, "[]\n[]\n[]\n"));
}

fn json_lines(out: &str) -> Vec<serde_json::Value> {
    out.lines().map(|line| serde_json::from_str(line).expect("json line")).collect()
}

#[test]
fn test_json_names_the_file_when_it_is_shown() {
    let dir = page();
    let file_of = |doc: &serde_json::Value| doc["file"].as_str().expect("file").to_string();

    for args in
        [&["-o", "json", "h1", "a.html", "none.html"][..], &["-o", "json", "-H", "h1", "a.html"]]
    {
        let (_, out) = run(&dir, args);
        let docs = json_lines(&out);

        assert_eq!(
            docs.len(),
            args.iter().filter(|a| a.rsplit_once('.').is_some_and(|(_, e)| e == "html")).count(),
            "{out}"
        );
        assert!(file_of(&docs[0]).ends_with("a.html"), "{out}");
        assert_eq!(docs[0]["results"].as_array().map(Vec::len), Some(1), "{out}");
    }
}

#[test]
fn test_json_named_results_are_wrapped_with_the_file() {
    let dir = page();
    let (code, out) = run(&dir, &["-o", "json", "-s", "t=h2", "a.html", "b.html"]);
    let docs = json_lines(&out);

    assert_eq!((code, docs.len()), (1, 2), "{out}");
    assert_eq!(docs[1]["results"]["t"], serde_json::json!([]), "{out}");
    assert!(docs[1]["file"].as_str().is_some_and(|f| f.ends_with("b.html")), "{out}");
}

#[test]
fn test_json_without_shown_file_name_keeps_its_shape() {
    let dir = page();

    let (_, out) = run(&dir, &["-o", "json", "h1", "a.html"]);
    assert!(json_lines(&out)[0].is_array(), "{out}");

    scrape(&dir).args(["-o", "json", "h1"]).write_stdin("<p>x</p>").assert().code(1).stdout("[]\n");
}

#[test]
fn test_json_attributes_follow_source_order() {
    let dir = inputs(&[("o.html", r#"<a id="1" class="c" href="/x" title="t" data-b="2">x</a>"#)]);

    for _ in 0..4 {
        let (_, out) = run(&dir, &["-o", "json", "a", "o.html"]);
        assert!(
            out.contains(r#""attrs":{"id":"1","class":"c","href":"/x","title":"t","data-b":"2"}"#),
            "{out}"
        );
    }
}

#[test]
fn test_csv_prints_one_header_with_a_file_column() {
    let dir = page();
    let (code, out) =
        run(&dir, &["-o", "csv", "-s", "title=h1", "-s", "link=a", "a.html", "b.html"]);

    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 4, "{out}");
    assert_eq!(lines[0], "file,title,link", "{out}");
    assert!(lines[1].ends_with("a.html,T1,L1"), "{out}");
    assert!(lines[2].ends_with("a.html,,L2"), "{out}");
    assert!(lines[3].ends_with("b.html,T2,"), "{out}");
}

#[test]
fn test_csv_keeps_the_header_when_the_first_file_fails() {
    let dir = page();
    let (code, out) = run(&dir, &["-o", "csv", "-s", "title=h1", "missing.html", "a.html"]);

    assert_eq!(code, 2);
    assert!(out.starts_with("file,title\n"), "{out}");
}

#[test]
fn test_csv_rejects_a_selector_named_file_next_to_the_file_column() {
    let dir = page();

    scrape(&dir)
        .args(["-o", "csv", "-s", "file=h1", "a.html", "b.html"])
        .assert()
        .code(4)
        .stdout("");
    assert_eq!(run(&dir, &["-o", "csv", "-s", "file=h1", "a.html"]), (0, "file\nT1\n".into()));
}

#[test]
fn test_null_delimiter_ends_named_text_records() {
    let dir = page();

    assert_eq!(run(&dir, &["-0", "-s", "t=h1", "a.html"]), (0, "t: T1\0".into()));
}

#[test]
fn test_with_filename_conflicts_with_no_filename() {
    let dir = page();

    scrape(&dir).args(["-H", "--no-filename", "h1", "a.html"]).assert().code(2).stdout("");
}

fn missing_attribute() -> TempDir {
    inputs(&[("m.html", r#"<a href="/a">1</a><a href="">2</a><a>3</a>"#)])
}

#[test]
fn test_attribute_text_and_html_skip_elements_without_it() {
    let dir = missing_attribute();

    assert_eq!(run(&dir, &["-a", "href", "a", "m.html"]), (0, "/a\n\n".into()));

    let (code, out) = run(&dir, &["-a", "href", "-o", "html", "a", "m.html"]);
    assert_eq!(code, 0);
    assert!(!out.contains("<a>3</a>"), "{out}");
}

#[test]
fn test_attribute_json_writes_null_for_a_missing_attribute() {
    let dir = missing_attribute();
    let (code, out) = run(&dir, &["-a", "href", "-o", "json", "a", "m.html"]);
    let docs = json_lines(&out);

    assert_eq!(code, 0);
    assert_eq!(docs[0][0]["text"], serde_json::json!("/a"), "{out}");
    assert_eq!(docs[0][1]["text"], serde_json::json!(""), "{out}");
    assert!(docs[0][2]["text"].is_null(), "{out}");
}

#[test]
fn test_attribute_csv_leaves_an_empty_cell_so_rows_stay_aligned() {
    let dir = inputs(&[("m.html", "<a>0</a><a href=x>1</a>")]);
    let args = ["-a", "href", "-o", "csv", "-s", "l=a", "-s", "m=a[href]", "m.html"];

    assert_eq!(run(&dir, &args), (0, "l,m\n,x\nx,\n".into()));
}

#[test]
fn test_attribute_absent_everywhere_exits_1() {
    let dir = missing_attribute();

    assert_eq!(run(&dir, &["-a", "nope", "a", "m.html"]), (1, String::new()));
}

#[test]
fn test_first_with_attribute_means_the_first_matching_element() {
    let dir = inputs(&[("m.html", "<a>0</a><a href=x>1</a>")]);

    assert_eq!(run(&dir, &["-1", "-a", "href", "a", "m.html"]), (1, String::new()));
}

#[test]
fn test_interactive_loads_the_given_file() {
    let dir = page();

    scrape(&dir)
        .args(["-i", "a.html"])
        .write_stdin("h1\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("[1] <h1> T1"));
}

#[cfg(feature = "url")]
#[test]
fn test_interactive_loads_the_given_url() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else { return };
        let _ = stream.read(&mut [0_u8; 4096]);
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n<h1>Remote</h1>");
    });
    let dir = page();

    let mut cmd = scrape(&dir);
    for var in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"]
    {
        cmd.env_remove(var);
    }
    cmd.args(["-i", "--url", &url])
        .write_stdin("h1\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("[1] <h1> Remote"));
}

#[test]
fn test_interactive_load_failure_exits_2() {
    let dir = page();

    scrape(&dir).args(["-i", "missing.html"]).write_stdin("h1\n").assert().code(2);
}

#[cfg(feature = "url")]
#[test]
fn test_interactive_rejects_two_inputs() {
    let dir = page();

    scrape(&dir).args(["-i", "a.html", "b.html"]).write_stdin("").assert().code(4);
    scrape(&dir)
        .args(["-i", "a.html", "--url", "http://127.0.0.1:9"])
        .write_stdin("")
        .assert()
        .code(4);
}

#[test]
fn test_interactive_rejects_options_it_would_ignore() {
    let dir = page();
    let options: [&[&str]; 10] = [
        &["-s", "t=h1"],
        &["-o", "json"],
        &["-a", "href"],
        &["-1"],
        &["-p"],
        &["-0"],
        &["-j", "2"],
        &["-H"],
        &["--no-filename"],
        &["--explain"],
    ];

    for option in options {
        let output = scrape(&dir).arg("-i").args(option).write_stdin("").output().expect("spawn");

        assert!(!output.status.success(), "{option:?}");
        assert!(output.stdout.is_empty(), "{option:?}");
    }
}

/// #425: buffering must not move a diagnostic before the results that precede it.
#[test]
fn test_stderr_and_stdout_keep_their_order() {
    let dir = page();
    let log = dir.path().join("log");
    let sink = fs::File::create(&log).expect("log");

    let status = std::process::Command::new(env!("CARGO_BIN_EXE_scrape"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-j", "1", "--no-filename", "h1", "a.html", "missing.html", "b.html"])
        .stdout(Stdio::from(sink.try_clone().expect("clone")))
        .stderr(Stdio::from(sink))
        .status()
        .expect("spawn");

    assert_eq!(status.code(), Some(2));
    let log = fs::read_to_string(log).expect("read");
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 3, "{log}");
    assert_eq!((lines[0], lines[2]), ("T1", "T2"), "{log}");
    assert!(lines[1].contains("missing.html"), "{log}");
}

#[test]
fn test_closed_stdout_ends_cleanly() {
    let dir = inputs(&[("big.html", &"<p>x</p>".repeat(20_000))]);
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_scrape"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["p", "big.html"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    drop(child.stdout.take());

    let output = child.wait_with_output().expect("wait");

    assert!(output.status.success(), "{:?}", output.status);
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
}
