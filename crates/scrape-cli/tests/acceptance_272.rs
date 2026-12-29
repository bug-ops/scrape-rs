//! Acceptance tests for #272 (`--url`, `--timeout`, `-o html`, `:tree`) and the #281 fetch log.

#[cfg(feature = "url")]
use std::{
    ffi::OsStr,
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Instant,
};
use std::{fs, time::Duration};

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

#[cfg(feature = "url")]
const LIMIT: usize = 10 * 1024 * 1024;

/// The variables a proxy is read from, in the order they are checked.
const PROXY_VARS: [&str; 6] =
    ["ALL_PROXY", "all_proxy", "HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"];

#[cfg(feature = "url")]
/// The name `variable` is reported under. Windows ignores the case of variable names, so the
/// uppercase spelling, which is checked first, matches there.
fn reported_name(variable: &str) -> String {
    if cfg!(windows) { variable.to_ascii_uppercase() } else { variable.to_string() }
}

fn scrape() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scrape"));
    for var in PROXY_VARS.into_iter().chain(["NO_PROXY", "no_proxy"]) {
        cmd.env_remove(var);
    }
    cmd.env_remove("RUST_LOG").timeout(Duration::from_secs(30));
    cmd
}

#[cfg(feature = "url")]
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

#[cfg(feature = "url")]
/// No `Content-Length`: the client has to enforce the limit while reading.
fn response(status: &str, body: &str) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n{body}")
        .into_bytes()
}

#[cfg(feature = "url")]
#[test]
fn test_url_fetches_and_extracts() {
    let url = serve_once(response("200 OK", "<h1>Remote</h1>"), Duration::ZERO);

    scrape().args(["--url", &url, "h1"]).assert().success().stdout("Remote\n");
}

#[cfg(feature = "url")]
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

#[cfg(feature = "url")]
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

#[cfg(feature = "url")]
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

#[cfg(feature = "url")]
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

#[cfg(feature = "url")]
#[test]
fn test_url_timeout_flag_bounds_a_slow_server() {
    let url = serve_once(response("200 OK", "<h1>late</h1>"), Duration::from_secs(20));
    let started = Instant::now();

    scrape().args(["--url", &url, "--timeout", "1", "h1"]).assert().code(2).stdout("");

    assert!(started.elapsed() < Duration::from_secs(10), "took {:?}", started.elapsed());
}

#[cfg(feature = "url")]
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

#[cfg(feature = "url")]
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

#[cfg(feature = "url")]
/// A listener that no client is expected to reach.
fn untouched_listener() -> (TcpListener, String) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else { panic!("bind failed") };
    let Ok(()) = listener.set_nonblocking(true) else { panic!("cannot poll") };
    let Ok(addr) = listener.local_addr() else { panic!("no local address") };
    (listener, format!("http://{addr}"))
}

#[cfg(feature = "url")]
fn assert_proxy_is_refused(variable: &str, proxy: impl AsRef<OsStr>, message: &str) {
    let (listener, url) = untouched_listener();
    let proxy = proxy.as_ref();

    scrape()
        .env(variable, proxy)
        .args(["--url", &url, "h1"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains(message))
        .stderr(predicate::str::contains("secret").not());

    assert!(listener.accept().is_err(), "{variable}={}: the server was contacted", proxy.display());
}

#[cfg(feature = "url")]
const NO_SOCKS: &str = "SOCKS proxies are not supported";

#[cfg(feature = "url")]
#[test]
fn test_url_with_a_socks_proxy_in_any_variable_is_refused() {
    for variable in PROXY_VARS {
        assert_proxy_is_refused(variable, "socks5://user:secret@127.0.0.1:9", NO_SOCKS);
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_with_any_socks_scheme_is_refused() {
    for scheme in ["socks", "socks4", "socks4a", "socks5", "socks5h", "SOCKS5"] {
        assert_proxy_is_refused("ALL_PROXY", format!("{scheme}://127.0.0.1:9"), NO_SOCKS);
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_uses_the_proxy_variable_checked_first() {
    let proxy = serve_once(response("200 OK", "<h1>Proxied</h1>"), Duration::ZERO);

    scrape()
        .env("ALL_PROXY", &proxy)
        .env("HTTP_PROXY", "socks5://127.0.0.1:9")
        .args(["--url", "http://example.invalid/", "h1"])
        .assert()
        .success()
        .stdout("Proxied\n");

    scrape()
        .env("ALL_PROXY", "socks5://127.0.0.1:9")
        .env("HTTP_PROXY", &proxy)
        .args(["--url", "http://example.invalid/", "h1"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("SOCKS proxies are not supported"));
}

#[cfg(feature = "url")]
#[test]
fn test_url_of_a_no_proxy_host_is_fetched_despite_a_socks_proxy() {
    for variable in ["NO_PROXY", "no_proxy"] {
        let url = serve_once(response("200 OK", "<h1>Direct</h1>"), Duration::ZERO);

        scrape()
            .env("ALL_PROXY", "socks5://127.0.0.1:9")
            .env(variable, "127.0.0.1")
            .args(["--url", &url, "h1"])
            .assert()
            .success()
            .stdout("Direct\n");
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_of_a_no_proxy_host_does_not_redirect_past_a_socks_proxy() {
    let (target, target_url) = untouched_listener();
    let location = target_url.replace("127.0.0.1", "localhost");
    let url = serve_once(
        format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n")
            .into_bytes(),
        Duration::ZERO,
    );

    scrape()
        .env("ALL_PROXY", "socks5://127.0.0.1:9")
        .env("NO_PROXY", "127.0.0.1")
        .args(["--url", &url, "h1"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("refused a redirect"));

    assert!(target.accept().is_err(), "the redirect target was contacted");
}

#[cfg(feature = "url")]
#[test]
fn test_repl_url_reports_a_socks_proxy() {
    let (listener, url) = untouched_listener();

    scrape()
        .env("ALL_PROXY", "socks5://127.0.0.1:9")
        .arg("-i")
        .write_stdin(format!(":url {url}\n:quit\n"))
        .assert()
        .success()
        .stdout(predicate::str::contains("Error fetching URL: SOCKS proxies are not supported"));

    assert!(listener.accept().is_err(), "the server was contacted");
}

#[cfg(feature = "url")]
#[test]
fn test_url_with_an_unparsable_proxy_variable_is_refused() {
    for variable in PROXY_VARS {
        assert_proxy_is_refused(
            variable,
            "socks5://user:secret@127.0.0.1:9 ",
            &format!("the proxy in {} cannot be parsed", reported_name(variable)),
        );
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_with_any_unparsable_proxy_value_is_refused() {
    for value in
        ["http://user:my secret@127.0.0.1:9", "ftp://secret@127.0.0.1:9", " ", "http://[secret"]
    {
        assert_proxy_is_refused("HTTPS_PROXY", value, "the proxy in HTTPS_PROXY cannot be parsed");
    }
}

#[cfg(feature = "url")]
#[cfg(unix)]
#[test]
fn test_url_with_a_proxy_variable_that_is_not_unicode_is_refused() {
    use std::os::unix::ffi::OsStrExt;

    assert_proxy_is_refused(
        "ALL_PROXY",
        OsStr::from_bytes(b"http://\xff:9"),
        "the proxy in ALL_PROXY cannot be parsed",
    );
}

#[cfg(feature = "url")]
#[test]
fn test_url_ignores_an_unparsable_variable_checked_after_the_proxy() {
    let proxy = serve_once(response("200 OK", "<h1>Proxied</h1>"), Duration::ZERO);

    scrape()
        .env("ALL_PROXY", &proxy)
        .env("HTTP_PROXY", "http://bad proxy")
        .args(["--url", "http://example.invalid/", "h1"])
        .assert()
        .success()
        .stdout("Proxied\n");

    scrape()
        .env("ALL_PROXY", "http://bad proxy")
        .env("HTTP_PROXY", &proxy)
        .args(["--url", "http://example.invalid/", "h1"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("the proxy in ALL_PROXY cannot be parsed"));
}

#[cfg(feature = "url")]
#[test]
fn test_url_treats_an_empty_proxy_variable_as_unset() {
    let url = serve_once(response("200 OK", "<h1>Direct</h1>"), Duration::ZERO);

    scrape().env("ALL_PROXY", "").args(["--url", &url, "h1"]).assert().success().stdout("Direct\n");
}

#[cfg(feature = "url")]
#[test]
fn test_url_of_a_no_proxy_host_is_fetched_despite_an_unparsable_variable() {
    for excluded in ["127.0.0.1", "example.com, 127.0.0.1", "127.0.*", "*"] {
        let url = serve_once(response("200 OK", "<h1>Direct</h1>"), Duration::ZERO);

        scrape()
            .env("ALL_PROXY", "http://bad proxy")
            .env("NO_PROXY", excluded)
            .args(["--url", &url, "h1"])
            .assert()
            .success()
            .stdout("Direct\n");
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_of_a_no_proxy_host_does_not_redirect_past_an_unparsable_variable() {
    let (target, target_url) = untouched_listener();
    let location = target_url.replace("127.0.0.1", "localhost");
    let url = serve_once(
        format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n")
            .into_bytes(),
        Duration::ZERO,
    );

    scrape()
        .env("ALL_PROXY", "http://bad proxy")
        .env("no_proxy", "127.0.0.1")
        .args(["--url", &url, "h1"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("refused a redirect"));

    assert!(target.accept().is_err(), "the redirect target was contacted");
}

#[cfg(feature = "url")]
#[test]
fn test_repl_url_reports_an_unparsable_proxy_variable() {
    let (listener, url) = untouched_listener();

    scrape()
        .env("http_proxy", "http://user:secret@127.0.0.1:9 ")
        .arg("-i")
        .write_stdin(format!(":url {url}\n:quit\n"))
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "Error fetching URL: the proxy in {}",
            reported_name("http_proxy")
        )))
        .stdout(predicate::str::contains("secret").not());

    assert!(listener.accept().is_err(), "the server was contacted");
}
