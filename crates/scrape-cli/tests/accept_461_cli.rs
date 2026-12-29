//! Acceptance tests for #461, #462, #463, #464 and #453 in the CLI.

#![cfg_attr(
    feature = "url",
    expect(clippy::expect_used, reason = "test helpers fail by panicking")
)]

use std::{fs, time::Duration};
#[cfg(feature = "url")]
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use assert_cmd::Command;
#[cfg(feature = "url")]
use predicates::prelude::*;
use tempfile::TempDir;

fn scrape() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scrape"));
    for var in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY"] {
        cmd.env_remove(var).env_remove(var.to_ascii_lowercase());
    }
    cmd.env_remove("RUST_LOG").timeout(Duration::from_secs(30));
    cmd
}

/// "Привет" in windows-1251.
#[cfg(feature = "url")]
const PRIVET: &[u8] = b"\xCF\xF0\xE8\xE2\xE5\xF2";

#[cfg(feature = "url")]
fn h1(text: &[u8]) -> Vec<u8> {
    [b"<h1>", text, b"</h1>"].concat()
}

/// Answers one request with `body` under `content_type`.
#[cfg(feature = "url")]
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

#[cfg(feature = "url")]
fn fetch(content_type: &str, body: &[u8], args: &[&str]) -> assert_cmd::assert::Assert {
    let url = serve(content_type, body);
    scrape().args(["--url", &url]).args(args).write_stdin("").assert()
}

#[cfg(feature = "url")]
fn utf16le(text: &str) -> Vec<u8> {
    [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

#[cfg(feature = "url")]
#[test]
fn test_url_unknown_charset_over_non_utf8_names_it_and_exits_2() {
    fetch("text/html; charset=bogus-1", &h1(PRIVET), &["h1"])
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("bogus-1"));
}

/// Passes before the change: a label browsers read over valid UTF-8 has to stay accepted.
#[cfg(feature = "url")]
#[test]
fn test_url_unknown_charset_over_valid_utf8_is_accepted() {
    fetch("text/html; charset=utf8mb4", &h1("Привет".as_bytes()), &["h1"])
        .success()
        .stdout("Привет\n");
}

#[cfg(feature = "url")]
#[test]
fn test_url_replacement_charset_fails_in_html_and_xml() {
    for label in ["iso-2022-kr", "hz-gb-2312"] {
        for mode in [&["h1"][..], &["--xml", "h1"]] {
            fetch(&format!("text/html; charset={label}"), b"<h1>seven bit</h1>", mode)
                .code(2)
                .stdout("")
                .stderr(predicate::str::contains(label));
        }
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_encoding_option_or_bom_decides_over_a_replacement_charset() {
    let header = "text/html; charset=iso-2022-kr";

    fetch(header, b"<h1>plain</h1>", &["--encoding", "utf-8", "h1"]).success().stdout("plain\n");

    let bom = [b"\xEF\xBB\xBF".as_slice(), &h1("Привет".as_bytes())].concat();
    fetch(header, &bom, &["h1"]).success().stdout("Привет\n");
}

#[cfg(feature = "url")]
#[test]
fn test_url_bom_wins_over_the_header_charset() {
    for args in [&["h1"][..], &["--xml", "h1"]] {
        fetch("text/xml; charset=utf-8", &utf16le("<h1>Привет</h1>"), args)
            .success()
            .stdout("Привет\n");
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_header_charset_applies_to_any_content_type() {
    let body = [b"<r>".as_slice(), &h1(PRIVET), b"</r>"].concat();
    for content_type in ["application/xhtml+xml", "application/xml", "application/rss+xml"] {
        let header = format!("{content_type}; charset=windows-1251");
        for args in [&["h1"][..], &["--xml", "h1"]] {
            fetch(&header, &body, args).success().stdout("Привет\n");
        }
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_detects_the_meta_declaration() {
    let body = [br#"<meta charset="windows-1251">"#.as_slice(), &h1(PRIVET)].concat();

    fetch("text/html", &body, &["h1"]).success().stdout("Привет\n");
    fetch("text/html", &body, &["--encoding", "auto", "h1"]).success().stdout("Привет\n");
}

#[cfg(feature = "url")]
#[test]
fn test_url_encoding_option_wins_over_header_and_meta() {
    let body = [br#"<meta charset="koi8-r">"#.as_slice(), &h1(PRIVET)].concat();

    fetch("text/html; charset=koi8-r", &body, &["--encoding", "windows-1251", "h1"])
        .success()
        .stdout("Привет\n");
}

#[cfg(feature = "url")]
#[test]
fn test_url_blank_charset_counts_as_absent() {
    for header in ["text/html; charset=", r#"text/html; charset="""#] {
        fetch(header, &h1(b"caf\xE9"), &["h1"]).success().stdout("café\n");
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_xml_without_charset_is_utf8_whatever_it_declares() {
    let body =
        [br#"<?xml version="1.0" encoding="windows-1251"?>"#.as_slice(), &h1(PRIVET)].concat();

    fetch("text/xml", &body, &["--xml", "h1"])
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("UTF-8"));
}

#[cfg(feature = "url")]
#[test]
fn test_url_keeps_the_last_character_of_a_transcoded_body() {
    let body = [b"<p>".as_slice(), &[0x97; 5462]].concat();

    fetch("text/html; charset=windows-1251", &body, &["p"])
        .success()
        .stdout(format!("{}\n", "—".repeat(5462)));
}

#[cfg(feature = "url")]
#[test]
fn test_url_size_limit_counts_the_body_before_charset_decoding() {
    // 6 MiB on the wire, 18 MiB once decoded to UTF-8.
    let body = [b"<h1>ok</h1><!--".as_slice(), &vec![0x97; 6 << 20], b"-->"].concat();

    fetch("text/html; charset=windows-1251", &body, &["h1"]).success().stdout("ok\n");
}

#[cfg(feature = "url")]
#[test]
fn test_repl_url_decodes_and_counts_the_bytes_received() {
    let body = [br#"<meta charset="windows-1251">"#.as_slice(), &h1(PRIVET)].concat();
    let url = serve("text/html", &body);

    scrape()
        .arg("-i")
        .write_stdin(format!(":url {url}\nh1\n:quit\n"))
        .assert()
        .success()
        .stdout(predicate::str::contains(format!("Loaded {} bytes of HTML", body.len())))
        .stdout(predicate::str::contains("[1] <h1> Привет"));
}

#[test]
fn test_output_format_conflicts_exit_2() {
    let dir = TempDir::new().expect("tempdir");
    fs::write(dir.path().join("a.html"), "<p>a</p>\n").expect("write");

    for args in [
        &["--strip", "-o", "html", "p"][..],
        &["--separator", ",", "-o", "html", "p"],
        &["--stream", "-a", "id", "-o", "json", "p"],
        &["--stream", "-a", "id", "-o", "html", "p"],
    ] {
        scrape().current_dir(dir.path()).args(args).arg("a.html").assert().code(2).stdout("");
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_unknown_encoding_option_is_ignored() {
    fetch("text/html; charset=windows-1251", &h1(PRIVET), &["--encoding", "nope", "h1"])
        .success()
        .stdout("Привет\n");
}

#[cfg(feature = "url")]
#[test]
fn test_url_encoding_option_still_conflicts_with_xml_and_interactive() {
    for args in [&["--xml", "h1"][..], &["-i"]] {
        scrape()
            .args(["--url", "http://127.0.0.1:9", "--encoding", "utf-8"])
            .args(args)
            .write_stdin("")
            .assert()
            .code(2)
            .stdout("")
            .stderr(predicate::str::contains("cannot be used with"));
    }
}

#[cfg(feature = "url")]
#[test]
fn test_url_xml_unknown_charset_over_non_utf8_names_it() {
    fetch("text/xml; charset=bogus-2", &h1(PRIVET), &["--xml", "h1"])
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("bogus-2"));
}

#[cfg(feature = "url")]
#[test]
fn test_url_xml_bytes_malformed_in_the_header_charset_exit_2() {
    fetch("text/xml; charset=utf-8", &h1(PRIVET), &["--xml", "h1"]).code(2).stdout("");
}
