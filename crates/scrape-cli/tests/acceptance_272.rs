//! Acceptance tests for #272 (`--url`, `--timeout`, `-o html`, `:tree`) and the #281 fetch log.

use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

const LIMIT: usize = 10 * 1024 * 1024;

fn scrape() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scrape"));
    for var in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"]
    {
        cmd.env_remove(var);
    }
    cmd.env_remove("RUST_LOG").timeout(Duration::from_secs(30));
    cmd
}

/// Serves one connection: reads the request, waits `delay`, writes `response`.
fn serve_once(response: Vec<u8>, delay: Duration) -> String {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else { panic!("bind failed") };
    let Ok(addr) = listener.local_addr() else { panic!("no local address") };
    thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else { return };
        let mut request = [0_u8; 4096];
        let _ = stream.read(&mut request);
        thread::sleep(delay);
        // The client may hang up early (size limit, timeout).
        let _ = stream.write_all(&response);
    });
    format!("http://{addr}")
}

/// No `Content-Length`: the client has to enforce the limit while reading.
fn response(status: &str, body: &str) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n{body}")
        .into_bytes()
}

#[test]
fn test_url_fetches_and_extracts() {
    let url = serve_once(response("200 OK", "<h1>Remote</h1>"), Duration::ZERO);

    scrape().args(["--url", &url, "h1"]).assert().success().stdout("Remote\n");
}

#[test]
fn test_url_decodes_the_charset_in_content_type() {
    // "Привет" encoded as Windows-1251, with no HTML metadata to hint at the encoding.
    let page = b"HTTP/1.1 200 OK\r\n\
                 Content-Type: text/html; charset=windows-1251\r\n\
                 Connection: close\r\n\r\n\
                 <h1>\xCF\xF0\xE8\xE2\xE5\xF2</h1>";
    let url = serve_once(page.to_vec(), Duration::ZERO);
    scrape().args(["--url", &url, "h1"]).assert().success().stdout("Привет\n");

    let url = serve_once(page.to_vec(), Duration::ZERO);
    scrape()
        .arg("-i")
        .write_stdin(format!(":url {url}\nh1\n:quit\n"))
        .assert()
        .success()
        .stdout(predicate::str::contains("Привет"));
}

#[test]
fn test_url_conflicts_with_files() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.html");
    fs::write(&file, "<h1>local</h1>").unwrap();

    scrape()
        .args(["--url", "http://127.0.0.1:9", "h1"])
        .arg(&file)
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn test_url_http_error_status_exits_2() {
    let url = serve_once(response("404 Not Found", "<h1>missing</h1>"), Duration::ZERO);

    scrape()
        .args(["--url", &url, "h1"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("404"));
}

#[test]
fn test_url_body_over_limit_exits_2() {
    let body = format!("<h1>big</h1>{}", "a".repeat(LIMIT));
    let url = serve_once(response("200 OK", &body), Duration::ZERO);

    scrape()
        .args(["--url", &url, "h1"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("exceeds 10485760 bytes"));
}

#[test]
fn test_url_timeout_flag_bounds_a_slow_server() {
    let url = serve_once(response("200 OK", "<h1>late</h1>"), Duration::from_secs(20));
    let started = Instant::now();

    scrape().args(["--url", &url, "--timeout", "1", "h1"]).assert().code(2).stdout("");

    assert!(started.elapsed() < Duration::from_secs(10), "took {:?}", started.elapsed());
}

#[test]
fn test_url_debug_log_names_host_but_not_path_or_query() {
    let url = serve_once(response("200 OK", "<h1>x</h1>"), Duration::ZERO);

    scrape()
        .env("RUST_LOG", "debug")
        .args(["--url", &format!("{url}/secret-path?token=secret-query"), "h1"])
        .assert()
        .success()
        .stderr(predicate::str::contains("127.0.0.1"))
        .stderr(predicate::str::contains("secret").not());
}

#[test]
fn test_html_output_stdin_prints_outer_html() {
    scrape()
        .args(["-o", "html", "p"])
        .write_stdin("<p class=\"x\"><b>bold</b></p>")
        .assert()
        .success()
        .stdout("<p class=\"x\"><b>bold</b></p>\n");
}

#[test]
fn test_html_output_files_prints_outer_html() {
    let dir = TempDir::new().unwrap();
    let files = [dir.path().join("a.html"), dir.path().join("b.html")];
    for file in &files {
        fs::write(file, "<p><b>bold</b></p>").unwrap();
    }

    scrape()
        .args(["-o", "html", "--no-filename", "p"])
        .args(&files)
        .assert()
        .success()
        .stdout("<p><b>bold</b></p>\n<p><b>bold</b></p>\n");
}

#[test]
fn test_markup_output_named_selectors_includes_outer_html() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.html");
    fs::write(&file, "<p><b>bold</b></p>").unwrap();

    for format in ["html", "json"] {
        scrape()
            .args(["-o", format, "-s", "para=p"])
            .write_stdin("<p><b>bold</b></p>")
            .assert()
            .success()
            .stdout(predicate::str::contains("<b>bold</b>"));
    }
    scrape()
        .args(["-o", "html", "-s", "para=p"])
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::contains("<p><b>bold</b></p>"));
}

#[test]
fn test_repl_tree_prints_indented_preorder() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("t.html");
    fs::write(&file, "<div id=\"m\" class=\"a b\"><p>x</p></div><span>y</span>").unwrap();

    scrape()
        .arg("-i")
        .write_stdin(format!(":load {}\n:tree\n:quit\n", file.display()))
        .assert()
        .success()
        .stdout(predicate::str::contains("  body\n    div#m.a.b\n      p\n    span\n"));
}

#[test]
fn test_repl_tree_is_capped_at_100_lines() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("t.html");
    fs::write(&file, "<p>x</p>".repeat(150)).unwrap();

    // html, head, body and 150 p elements: 153 in total.
    scrape()
        .arg("-i")
        .write_stdin(format!(":load {}\n:tree\n:quit\n", file.display()))
        .assert()
        .success()
        .stdout(predicate::str::contains("... 53 more elements"));
}

#[test]
fn test_url_malformed_redirect_does_not_leak_location_into_stderr() {
    let redirect = "HTTP/1.1 302 Found\r\nLocation: \
                    ../../../cb?code=SECRET_TOKEN_123\r\nConnection: close\r\n\r\n";
    let url = serve_once(redirect.as_bytes().to_vec(), Duration::ZERO);

    scrape()
        .args(["--url", &url, "h1"])
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("SECRET_TOKEN_123").not())
        .stderr(predicate::str::contains("cb?code").not());
}
