//! Acceptance tests for #427: results are written as inputs finish.

#![cfg(unix)]
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use tempfile::TempDir;

#[test]
fn test_first_result_is_written_while_a_later_file_is_still_open() {
    let dir = TempDir::new().expect("tempdir");
    fs::write(dir.path().join("a.html"), "<h1>A</h1>").expect("write");
    let fifo = dir.path().join("b.html");
    assert!(Command::new("mkfifo").arg(&fifo).status().expect("mkfifo").success());
    let mut child = Command::new(env!("CARGO_BIN_EXE_scrape"))
        .current_dir(dir.path())
        .args(["-j", "2", "h1", "a.html", "b.html"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    let stdout = child.stdout.take().expect("stdout");
    let (send, receive) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        let _ = send.send(line);
        let mut rest = String::new();
        let _ = reader.read_to_string(&mut rest);
        rest
    });

    let Ok(first) = receive.recv_timeout(Duration::from_secs(20)) else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("nothing written before the last input finished");
    };
    fs::write(&fifo, "<h1>B</h1>").expect("feed the fifo");

    assert_eq!(first, "a.html: A\n");
    assert_eq!(reader.join().expect("reader"), "b.html: B\n");
    assert!(child.wait().expect("wait").success());
}
