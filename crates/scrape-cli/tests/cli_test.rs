//! CLI integration tests.

use std::{
    fs,
    io::{BufRead as _, BufReader, Write as _},
    path::PathBuf,
    process::{self, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

fn scrape() -> Command {
    Command::new(env!("CARGO_BIN_EXE_scrape"))
}

#[test]
fn test_basic_extraction() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.html");
    fs::write(&file, "<html><body><h1>Hello World</h1></body></html>").unwrap();

    scrape().arg("h1").arg(&file).assert().success().stdout("Hello World\n");
}

#[test]
fn test_stdin_input() {
    scrape().arg("h1").write_stdin("<h1>From Stdin</h1>").assert().success().stdout("From Stdin\n");
}

#[test]
fn test_json_output() {
    scrape()
        .args(["-o", "json", "h1"])
        .write_stdin("<h1>Test</h1>")
        .assert()
        .success()
        .stdout(predicate::str::contains("\"text\":\"Test\""));
}

#[test]
fn test_attribute_extraction() {
    scrape()
        .args(["-a", "href", "a"])
        .write_stdin("<a href=\"/page\">Link</a>")
        .assert()
        .success()
        .stdout("/page\n");
}

#[test]
fn test_named_selectors() {
    scrape()
        .args(["-o", "json", "-s", "title=h1", "-s", "link=a"])
        .write_stdin("<h1>Title</h1><a href=\"/\">Link</a>")
        .assert()
        .success()
        .stdout(predicate::str::contains("\"title\""));
}

#[test]
fn test_first_only() {
    scrape()
        .args(["-1", "p"])
        .write_stdin("<p>First</p><p>Second</p>")
        .assert()
        .success()
        .stdout("First\n");
}

#[test]
fn test_invalid_selector() {
    scrape()
        .arg("div[[[")
        .write_stdin("<div>Test</div>")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("selector"));
}

#[test]
fn test_no_matches() {
    scrape().arg(".nonexistent").write_stdin("<div>Test</div>").assert().code(1);
}

#[test]
fn test_multiple_files() {
    let dir = TempDir::new().unwrap();
    let path_a = dir.path().join("a.html");
    let path_b = dir.path().join("b.html");
    fs::write(&path_a, "<h1>File A</h1>").unwrap();
    fs::write(&path_b, "<h1>File B</h1>").unwrap();

    scrape()
        .arg("h1")
        .arg(&path_a)
        .arg(&path_b)
        .assert()
        .success()
        .stdout(predicate::str::contains("a.html"))
        .stdout(predicate::str::contains("File A"))
        .stdout(predicate::str::contains("b.html"))
        .stdout(predicate::str::contains("File B"));
}

#[test]
fn test_null_delimiter() {
    scrape().args(["-0", "p"]).write_stdin("<p>A</p><p>B</p>").assert().success().stdout("A\0B\0");
}

#[test]
fn test_html_output() {
    scrape()
        .args(["-o", "html", "span"])
        .write_stdin("<span class=\"test\">Hello</span>")
        .assert()
        .success()
        .stdout(predicate::str::contains("Hello"));
}

#[test]
fn test_csv_named_selectors() {
    scrape()
        .args(["-o", "csv", "-s", "name=td:first-child", "-s", "value=td:last-child"])
        .write_stdin("<table><tr><td>A</td><td>1</td></tr></table>")
        .assert()
        .success()
        .stdout(predicate::str::contains("name"));
}

#[test]
fn test_pretty_json() {
    scrape()
        .args(["-o", "json", "-p", "h1"])
        .write_stdin("<h1>Test</h1>")
        .assert()
        .success()
        .stdout(predicate::str::contains("\n"));
}

#[test]
fn test_missing_selector() {
    scrape().assert().code(4).stderr(predicate::str::contains("SELECTOR"));
}

#[test]
fn test_select_reads_every_positional_as_a_file() {
    scrape()
        .args(["-s", "t=h1", "missing.html"])
        .write_stdin("")
        .timeout(Duration::from_secs(30))
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("missing.html"));
}

#[test]
fn test_csv_requires_named_selectors() {
    scrape()
        .args(["-o", "csv", "h1"])
        .write_stdin("<h1>Test</h1>")
        .assert()
        .code(4)
        .stderr(predicate::str::contains("CSV"));
}

#[test]
fn test_quiet_mode() {
    scrape()
        .args(["-q", "div[[["])
        .write_stdin("<div>Test</div>")
        .assert()
        .code(2)
        .stderr(predicate::str::is_empty());
}

#[test]
fn test_no_filename_flag() {
    let dir = TempDir::new().unwrap();
    let path_a = dir.path().join("a.html");
    let path_b = dir.path().join("b.html");
    fs::write(&path_a, "<h1>File A</h1>").unwrap();
    fs::write(&path_b, "<h1>File B</h1>").unwrap();

    scrape()
        .arg("--no-filename")
        .arg("h1")
        .arg(&path_a)
        .arg(&path_b)
        .assert()
        .success()
        .stdout(predicate::str::contains("File A"))
        .stdout(predicate::str::contains("File B"))
        .stdout(predicate::str::contains("a.html").not());
}

#[test]
fn test_with_filename_flag() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("test.html");
    fs::write(&file, "<h1>Test</h1>").unwrap();

    scrape()
        .arg("-H")
        .arg("h1")
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::contains("test.html"));
}

#[test]
fn test_multiple_matches() {
    scrape()
        .arg("li")
        .write_stdin("<ul><li>One</li><li>Two</li><li>Three</li></ul>")
        .assert()
        .success()
        .stdout("One\nTwo\nThree\n");
}

#[test]
fn test_complex_selector() {
    scrape()
        .arg("div.container > ul#list > li.item")
        .write_stdin(
            r#"<div class="container"><ul id="list"><li class="item">Match</li></ul></div>"#,
        )
        .assert()
        .success()
        .stdout("Match\n");
}

#[test]
fn test_nonexistent_file() {
    scrape()
        .arg("h1")
        .arg("/nonexistent/file.html")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("nonexistent"));
}

// Phase 19 Tests - Selector Explanation

#[test]
fn test_explain_simple_selector() {
    scrape()
        .args(["--explain", "div.container"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Selector: div.container"))
        .stdout(predicate::str::contains("Specificity:"));
}

#[test]
fn test_explain_complex_selector() {
    scrape()
        .args(["--explain", "#main > ul.nav li a[href]"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Selector:"))
        .stdout(predicate::str::contains("Specificity:"));
}

#[test]
fn test_explain_invalid_selector() {
    scrape()
        .args(["--explain", "div[[["])
        .assert()
        .code(2)
        .stderr(predicate::str::starts_with("Error: invalid selector at line 1, column "))
        .stderr(predicate::str::contains("invalid selector").count(1));
}

#[test]
fn test_explain_requires_selector() {
    scrape().args(["--explain"]).assert().code(2).stderr(predicate::str::contains("requires"));
}

#[test]
fn test_explain_with_attribute_selector() {
    scrape()
        .args(["--explain", "a[href^='https']"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Selector:"));
}

#[test]
fn test_explain_with_pseudo_class() {
    scrape()
        .args(["--explain", "li:first-child"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Selector:"));
}

#[test]
fn test_explain_universal_selector() {
    scrape()
        .args(["--explain", "*"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Selector:"));
}

#[test]
fn test_explain_descendant_combinator() {
    scrape()
        .args(["--explain", "div span"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Selector:"));
}

#[test]
fn test_explain_child_combinator() {
    scrape()
        .args(["--explain", "ul > li"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Selector:"));
}

#[test]
fn test_explain_adjacent_sibling() {
    scrape()
        .args(["--explain", "h1 + p"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Selector:"));
}

#[test]
fn test_explain_multiple_classes() {
    scrape()
        .args(["--explain", ".class1.class2.class3"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Selector:"));
}

// Edge case tests for complex selectors

#[test]
fn test_deeply_nested_selector() {
    scrape()
        .arg("html > body > div > main > section > article > p > span")
        .write_stdin(
            "<html><body><div><main><section><article><p><span>Deep</span></p></article></\
             section></main></div></body></html>",
        )
        .assert()
        .success()
        .stdout("Deep\n");
}

#[test]
fn test_selector_with_unicode_content() {
    scrape()
        .arg("p.emoji")
        .write_stdin(r#"<p class="emoji">🚀 Unicode Test 你好</p>"#)
        .assert()
        .success()
        .stdout(predicate::str::contains("🚀 Unicode Test 你好"));
}

#[test]
fn test_empty_selector_error() {
    scrape().arg("").write_stdin("<div>Test</div>").assert().code(2);
}

#[test]
fn test_malformed_html_with_warnings() {
    scrape()
        .arg("p")
        .write_stdin("<html><body><p>Unclosed paragraph<div>Nested div</div>")
        .assert()
        .success()
        .stdout(predicate::str::contains("Unclosed paragraph"));
}

#[test]
fn test_large_document_performance() {
    use std::fmt::Write;
    let items = (0..1000).fold(String::new(), |mut acc, i| {
        let _ = write!(acc, "<div class='item{i}'>Item {i}</div>");
        acc
    });
    let large_html = format!("<html><body>{items}</body></html>");
    scrape().arg("div").write_stdin(large_html).assert().success();
}

#[test]
fn test_very_large_document() {
    use std::fmt::Write;
    let items = (0..10000).fold(String::new(), |mut acc, i| {
        let _ = write!(acc, "<p id='p{i}'>Para {i}</p>");
        acc
    });
    let very_large = format!("<html><body>{items}</body></html>");
    scrape().arg("p").write_stdin(very_large).assert().success();
}

#[test]
fn test_html_named_comments_end_with_the_record_delimiter() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.html"), "<h1>A</h1>").unwrap();

    for (null, end) in [(None, "\n"), (Some("-0"), "\0")] {
        scrape()
            .current_dir(dir.path())
            .args(null)
            .args(["-H", "-o", "html", "-s", "t=h1", "a.html"])
            .assert()
            .success()
            .stdout(format!("<!-- a.html -->{end}<!-- t -->{end}<h1>A</h1>{end}"));
    }
}

/// A readable file next to a missing one, to exercise per-file failures.
fn good_and_missing(dir: &TempDir) -> [PathBuf; 2] {
    let good = dir.path().join("good.html");
    let Ok(()) = fs::write(&good, "<h1>Good</h1>") else { panic!("write failed") };
    [good, dir.path().join("missing.html")]
}

#[test]
fn test_multi_file_errors_name_the_file_unless_quiet() {
    let dir = TempDir::new().unwrap();
    let files = good_and_missing(&dir);

    for select in [vec!["h1"], vec!["-s", "t=h1"]] {
        scrape()
            .args(&select)
            .args(&files)
            .assert()
            .code(2)
            .stdout(predicate::str::contains("Good"))
            .stderr(predicate::str::contains("missing.html"));
        scrape()
            .arg("-q")
            .args(&select)
            .args(&files)
            .assert()
            .code(2)
            .stdout(predicate::str::contains("Good"))
            .stderr("");
    }
}

#[cfg(feature = "url")]
#[test]
fn test_repl_url_honors_the_timeout_flag() {
    // Never accepted: the connection opens, but no response ever comes.
    let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else { panic!("bind failed") };
    let Ok(addr) = listener.local_addr() else { panic!("no local address") };

    scrape()
        .env_remove("http_proxy")
        .env_remove("HTTP_PROXY")
        .env_remove("ALL_PROXY")
        .env_remove("all_proxy")
        .args(["-i", "--timeout", "1"])
        .write_stdin(format!(":url http://{addr}\n:quit\n"))
        // Below the 30 s default, so ignoring the flag fails the test.
        .timeout(Duration::from_secs(15))
        .assert()
        .success()
        .stdout(predicate::str::contains("Error fetching URL: request timed out"));
}

#[cfg(feature = "url")]
#[test]
fn test_oversized_timeout_is_rejected() {
    for timeout in ["86401", "18446744073709551615"] {
        scrape()
            .args(["--timeout", timeout, "--url", "http://127.0.0.1:9", "h1"])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("--timeout"));
    }
}

// Exit codes, parse limits and closed pipes (#307, #308, #309)

fn write_file(dir: &TempDir, name: &str, html: &str) -> PathBuf {
    let path = dir.path().join(name);
    let Ok(()) = fs::write(&path, html) else { panic!("write failed") };
    path
}

#[test]
fn test_invalid_selector_with_files_exits_2_and_is_reported_once() {
    let dir = TempDir::new().unwrap();
    let files = [write_file(&dir, "a.html", "<p>a</p>"), write_file(&dir, "b.html", "<p>b</p>")];

    for args in [&["div["][..], &["-s", "x=div["]] {
        let output = scrape().args(args).args(&files).assert().code(2).stdout("");
        let stderr = String::from_utf8_lossy(&output.get_output().stderr).into_owned();
        assert_eq!(stderr.matches("Invalid CSS selector").count(), 1, "{stderr}");
    }
}

#[test]
fn test_quiet_invalid_selector_with_files_exits_2() {
    let dir = TempDir::new().unwrap();
    let file = write_file(&dir, "a.html", "<p>a</p>");

    scrape().args(["-q", "div["]).arg(file).assert().code(2).stdout("").stderr("");
}

#[test]
fn test_exceeding_max_depth_is_reported_for_stdin() {
    for args in [&["div"][..], &["-s", "x=div"]] {
        scrape()
            .args(args)
            .write_stdin("<div>".repeat(600))
            .assert()
            .code(2)
            .stdout("")
            .stderr(predicate::str::contains("maximum nesting depth of 512 exceeded"));
    }
}

#[test]
fn test_exceeding_max_depth_is_reported_per_file() {
    let dir = TempDir::new().unwrap();
    let deep = write_file(&dir, "deep.html", &"<div>".repeat(600));
    let flat = write_file(&dir, "flat.html", "<div>ok</div>");

    scrape()
        .arg("div")
        .args([deep, flat])
        .assert()
        .code(2)
        .stdout(predicate::str::contains("ok"))
        .stderr(predicate::str::contains("deep.html: maximum nesting depth"));
}

#[test]
fn test_repl_load_reports_exceeded_max_depth() {
    let dir = TempDir::new().unwrap();
    let deep = write_file(&dir, "deep.html", &"<div>".repeat(600));

    scrape()
        .arg("-i")
        .write_stdin(format!(":load {}\n:quit\n", deep.display()))
        .assert()
        .success()
        .stdout(predicate::str::contains("maximum nesting depth of 512 exceeded"))
        .stdout(predicate::str::contains("Loaded").not());
}

/// Runs `scrape` with a stdout whose reader is already gone.
fn run_with_closed_stdout(args: &[&str], stdin: &str) -> Output {
    let Ok((reader, writer)) = std::io::pipe() else { panic!("no pipe") };
    drop(reader);
    let child = process::Command::new(env!("CARGO_BIN_EXE_scrape"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(writer)
        .stderr(Stdio::piped())
        .spawn();
    let Ok(mut child) = child else { panic!("spawn failed") };
    if let Some(mut pipe) = child.stdin.take() {
        // The child may exit without reading all of it.
        let _ = pipe.write_all(stdin.as_bytes());
    }
    let Ok(output) = child.wait_with_output() else { panic!("wait failed") };
    output
}

#[test]
fn test_closed_stdout_is_a_quiet_normal_end() {
    let html = "<p>text</p>".repeat(10_000);
    let runs: [(&[&str], &str); 6] = [
        (&["p"], &html),
        (&["-o", "json", "p"], &html),
        (&["-o", "html", "p"], &html),
        (&["-o", "csv", "-s", "x=p"], &html),
        (&["--explain", "p"], ""),
        (&["-i"], ":help\n:quit\n"),
    ];

    for (args, stdin) in runs {
        let output = run_with_closed_stdout(args, stdin);
        assert!(output.status.success(), "{args:?}: {output:?}");
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{args:?}");
    }
}

#[test]
fn test_repl_input_that_is_not_utf8_exits_2() {
    scrape()
        .arg("-i")
        .write_stdin(&b"\xff\n"[..])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("UTF-8"));
}

#[test]
fn test_invalid_selector_error_names_selector_and_cause() {
    scrape()
        .arg("div[")
        .write_stdin("<div></div>")
        .assert()
        .failure()
        .stderr(predicate::str::contains("Invalid CSS selector 'div[': "));
}

#[test]
fn test_invalid_named_selector_error_names_selector_and_cause() {
    scrape()
        .args(["--select", "title=div["])
        .write_stdin("<div></div>")
        .assert()
        .failure()
        .stderr(predicate::str::contains("Invalid CSS selector 'div[' for 'title': "));
}

#[test]
fn test_stream_stops_reading_once_its_reader_is_gone() {
    let mut child = process::Command::new(env!("CARGO_BIN_EXE_scrape"))
        .args(["--stream", "-a", "href", "a"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    // Endless input: it ends only when scrape stops reading. The end tags keep the parser below
    // its memory limit, which would otherwise end the run by itself.
    let feeder = thread::spawn(move || while stdin.write_all(b"<a href=x></a>\n").is_ok() {});
    let mut first = String::new();
    // Dropping the reader after one line closes the pipe, as `head -1` does.
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut first).unwrap();

    let deadline = Instant::now() + Duration::from_secs(20);
    let status = loop {
        match child.try_wait().unwrap() {
            Some(status) => break Some(status),
            None if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            None => break None,
        }
    };
    if status.is_none() {
        child.kill().unwrap();
        child.wait().unwrap();
    }
    feeder.join().unwrap();

    assert_eq!(first, "x\n");
    assert_eq!(status.expect("scrape kept reading after its reader left").code(), Some(0));
}

#[test]
fn test_stream_fails_on_input_that_is_not_utf8_as_the_dom_mode_does() {
    for html in [&b"<a href=1><a href=caf\xe9>"[..], b"<a href=1>\xc3"] {
        scrape().args(["-a", "href", "a"]).write_stdin(html).assert().code(2);
        scrape()
            .args(["--stream", "-a", "href", "a"])
            .write_stdin(html)
            .assert()
            .code(2)
            .stdout("1\n")
            .stderr("Error: stream did not contain valid UTF-8\n");
    }
}

#[test]
fn test_stream_names_the_file_that_is_not_utf8_and_reads_the_others() {
    let dir = TempDir::new().unwrap();
    let bad = dir.path().join("bad.html");
    fs::write(&bad, b"<a href=caf\xe9>").unwrap();
    let good = write_file(&dir, "good.html", "<a href=caf\u{e9}>");

    scrape()
        .args(["--stream", "--no-filename", "-a", "href", "a"])
        .args([&bad, &good])
        .assert()
        .code(2)
        .stdout("caf\u{e9}\n")
        .stderr(format!("{}: stream did not contain valid UTF-8\n", bad.display()));
}

#[cfg(not(feature = "url"))]
#[test]
fn test_help_does_not_mention_url_without_the_feature() {
    scrape().arg("--help").assert().success().stdout(predicate::str::contains("--url").not());
}
