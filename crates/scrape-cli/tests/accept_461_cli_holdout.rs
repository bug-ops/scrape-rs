//! Holdout acceptance tests for #461, #462, #463 and #453 in the CLI.

#![cfg(feature = "url")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

use assert_cmd::Command;
use predicates::prelude::*;

fn scrape() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scrape"));
    for var in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY"] {
        cmd.env_remove(var).env_remove(var.to_ascii_lowercase());
    }
    cmd.env_remove("RUST_LOG").timeout(Duration::from_secs(30));
    cmd
}

/// "Привет" in windows-1251.
const PRIVET: &[u8] = b"\xCF\xF0\xE8\xE2\xE5\xF2";

fn h1(text: &[u8]) -> Vec<u8> {
    [b"<h1>", text, b"</h1>"].concat()
}

fn serve(content_type: &str, body: &[u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    let response = [
        format!("HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nConnection: close\r\n\r\n")
            .as_bytes(),
        body,
    ]
    .concat();
    thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else { return };
        let _ = stream.read(&mut [0_u8; 4096]);
        let _ = stream.write_all(&response);
    });
    url
}

fn fetch(content_type: &str, body: &[u8], args: &[&str]) -> assert_cmd::assert::Assert {
    let url = serve(content_type, body);
    scrape().args(["--url", &url]).args(args).write_stdin("").assert()
}

#[test]
fn test_url_more_replacement_charsets_fail_even_for_ascii_with_meta() {
    for label in ["iso-2022-cn", "replacement"] {
        fetch(&format!("text/html; charset={label}"), b"<meta charset=utf-8><h1>x</h1>", &["h1"])
            .code(2)
            .stdout("")
            .stderr(predicate::str::contains(label));
    }
}

#[test]
fn test_url_server_charset_is_cut_to_40_characters_in_the_message() {
    let label = "a".repeat(200);

    fetch(&format!("text/html; charset={label}"), &h1(PRIVET), &["h1"])
        .code(2)
        .stderr(predicate::str::contains("a".repeat(40)))
        .stderr(predicate::str::contains("a".repeat(41)).not());
}

#[test]
fn test_url_debug_log_reports_the_encoding_without_the_path() {
    let url = serve("text/html; charset=windows-1251", &h1(PRIVET));

    scrape()
        .env("RUST_LOG", "scrape=debug")
        .args(["--url", &format!("{url}/secret-path?token=secret-query"), "h1"])
        .assert()
        .success()
        .stderr(predicate::str::contains("windows-1251"))
        .stderr(predicate::str::contains("secret").not());
}

#[test]
fn test_interactive_url_decodes_the_initial_page() {
    let body = [br#"<meta charset="windows-1251">"#.as_slice(), &h1(PRIVET)].concat();
    let url = serve("text/html", &body);

    scrape()
        .args(["-i", "--url", &url])
        .write_stdin("h1\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("[1] <h1> Привет"));
}

#[test]
fn test_repl_url_reports_an_unsupported_charset_and_keeps_the_session() {
    let url = serve("text/html; charset=iso-2022-kr", b"<h1>x</h1>");

    scrape()
        .arg("-i")
        .write_stdin(format!(":url {url}\n:history\n:quit\n"))
        .assert()
        .success()
        .stdout(predicate::str::contains("Error parsing HTML:"))
        .stdout(predicate::str::contains("iso-2022-kr"));
}
