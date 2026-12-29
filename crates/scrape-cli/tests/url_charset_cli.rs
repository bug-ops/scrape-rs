//! `--url` with a `Content-Type` header that is not ASCII (#466).

#![cfg(feature = "url")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

use assert_cmd::Command;

/// `<h1>Привет</h1>` in windows-1251.
const PAGE: &[u8] = b"<h1>\xCF\xF0\xE8\xE2\xE5\xF2</h1>";

/// Fetches [`PAGE`] served under the raw bytes of `content_type`.
fn fetch(content_type: &[u8]) -> assert_cmd::assert::Assert {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    let response = [
        b"HTTP/1.1 200 OK\r\nContent-Type: ".as_slice(),
        content_type,
        b"\r\nConnection: close\r\n\r\n",
        PAGE,
    ]
    .concat();
    thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else { return };
        let _ = stream.read(&mut [0_u8; 4096]);
        let _ = stream.write_all(&response);
    });

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_scrape"));
    for var in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY"] {
        cmd.env_remove(var).env_remove(var.to_ascii_lowercase());
    }
    cmd.env_remove("RUST_LOG").timeout(Duration::from_secs(30));
    cmd.args(["--url", &url, "h1"]).write_stdin("").assert()
}

#[test]
fn test_url_charset_is_read_from_a_header_with_non_ascii_bytes() {
    for header in [
        b"text/html; charset=windows-1251; name=\"r\xE9sum\xE9\"".as_slice(),
        b"text/html; name=\"r\xC3\xA9sum\xC3\xA9\"; charset=\"windows-1251\"",
    ] {
        fetch(header).success().stdout("Привет\n");
    }
}

#[test]
fn test_url_non_ascii_charset_is_unknown_and_not_echoed() {
    // U+202E would reverse the text of a terminal that printed it.
    fetch(b"text/html; charset=x\xE2\x80\xAE").code(2).stdout("").stderr(
        "Error: unsupported charset in the Content-Type header: x\u{fffd}\u{fffd}\u{fffd}\n",
    );
}
