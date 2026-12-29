//! The interactive banner (#478, #472) and a `;` inside a quoted `Content-Type` value (#471).

mod common;

use common::{dir, run_stdin};

#[test]
fn test_interactive_banner_points_to_help() {
    let run = run_stdin(&dir(&[]), &["-i"], ":quit\n");

    assert!(run.out.contains(":help"), "{}", run.out);
    assert!(!run.out.contains(":load"), "{}", run.out);
}

#[cfg(not(feature = "url"))]
#[test]
fn test_interactive_offers_no_url_command_without_the_feature() {
    let run = run_stdin(&dir(&[]), &["-i"], "h1\n:help\n:quit\n");

    assert!(!run.out.contains(":url"), "{}", run.out);
}

#[cfg(feature = "url")]
#[test]
fn test_url_charset_ignores_a_charset_inside_a_quoted_parameter() {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else { return };
        let _ = stream.read(&mut [0_u8; 4096]);
        let _ = stream.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=windows-1251; \
              name=\"a; charset=koi8-r; b\"\r\nConnection: close\r\n\r\n<h1>\xCF\xF0</h1>",
        );
    });

    let run = run_stdin(&dir(&[]), &["--url", &url, "h1"], "");

    assert_eq!((run.code, run.out.as_str()), (0, "Пр\n"), "{}", run.err);
}
