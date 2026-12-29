//! Printing absolute URLs with `--absolute-urls` (#484).

#![cfg(feature = "url")]

mod common;

use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use common::{assert_prints, assert_refused, dir, run_stdin};

const BASE: &[&str] = &["--absolute-urls", "--base-url", "https://example.com/d/p.html"];

#[test]
fn test_absolute_urls_resolves_attributes_against_the_base_url() {
    let html = "<a href=x.html>1</a><a href=/y>2</a><a href=//other.org/z>3</a>";

    assert_prints(
        html,
        &[BASE, &["-a", "href", "a"]].concat(),
        "https://example.com/d/x.html\nhttps://example.com/y\nhttps://other.org/z\n",
    );
}

#[test]
fn test_absolute_urls_prefers_the_base_element() {
    assert_prints(
        "<base href=/e/><a href=x>1</a>",
        &[BASE, &["-a", "href", "a"]].concat(),
        "https://example.com/e/x\n",
    );
    assert_prints(
        "<base href=https://h.org/><a href=x>1</a>",
        &["--absolute-urls", "-a", "href", "a"],
        "https://h.org/x\n",
    );
}

#[test]
fn test_absolute_urls_resolves_against_the_address_after_a_redirect() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let origin = format!("http://{}", listener.local_addr().expect("address"));
    thread::spawn(move || {
        for response in [
            "HTTP/1.1 302 Found\r\nLocation: /docs/index.html\r\nContent-Length: 0\r\nConnection: \
             close\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<a \
             href=x.html>x</a>",
        ] {
            let Ok((mut stream, _)) = listener.accept() else { return };
            let _ = stream.read(&mut [0_u8; 4096]);
            let _ = stream.write_all(response.as_bytes());
        }
    });

    let start = format!("{origin}/start");
    let run = run_stdin(&dir(&[]), &["-u", &start, "--absolute-urls", "-a", "href", "a"], "");

    assert_eq!((run.code, run.out), (0, format!("{origin}/docs/x.html\n")), "{}", run.err);
}

#[test]
fn test_absolute_urls_refuses_runs_that_print_no_url() {
    assert_refused(&["--absolute-urls", "a"], 2, "--absolute-urls");
    assert_refused(&["--base-url", "https://h/", "-a", "href", "a"], 2, "--base-url");
    assert_refused(&["--absolute-urls", "--stream", "-a", "href", "a"], 2, "--absolute-urls");
}
