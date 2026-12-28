//! Acceptance runner for the shared text, byte and selector cases in the CLI.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::{fs, time::Duration};

use assert_cmd::Command;
use serde_json::Value;
use tempfile::TempDir;

/// Exit code, stdout and stderr of one run.
fn run(dir: &TempDir, args: &[&str], stdin: &[u8]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_scrape"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .timeout(Duration::from_secs(30))
        .args(args)
        .write_stdin(stdin)
        .output()
        .expect("spawn");
    (
        output.status.code().expect("exit code"),
        String::from_utf8(output.stdout).expect("utf-8"),
        String::from_utf8(output.stderr).expect("utf-8"),
    )
}

fn inputs(files: &[(&str, &[u8])]) -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    for (name, content) in files {
        fs::write(dir.path().join(name), content).expect("write");
    }
    dir
}

const CASES: [&str; 2] = [
    include_str!("../../../tests/shared/io_cases.json"),
    include_str!("../../../tests/shared/io_cases_holdout.json"),
];

fn cases(section: &str) -> Vec<Value> {
    CASES
        .iter()
        .flat_map(|file| {
            let all: Value = serde_json::from_str(file).expect("fixture");
            all[section].as_array().expect(section).clone()
        })
        .collect()
}

fn text<'a>(case: &'a Value, key: &str) -> &'a str {
    case[key].as_str().expect(key)
}

#[test]
fn test_shared_text_cases() {
    let dir = inputs(&[]);
    for case in cases("text") {
        let Some(selector) = case["selector"].as_str() else { continue };
        if case["include_comments"] == true {
            continue;
        }
        let separator = format!("--separator={}", text(&case, "separator"));
        let mut args = vec![];
        if !text(&case, "separator").is_empty() {
            args.push(separator.as_str());
        }
        if case["strip"] == true {
            args.push("--strip");
        }
        args.push(selector);

        let (_, stdout, stderr) = run(&dir, &args, text(&case, "html").as_bytes());

        let expected = format!("{}\n", text(&case, "expected"));
        assert_eq!(stdout, expected, "{}: {stderr}", case["id"]);
    }
}

#[test]
fn test_shared_byte_cases() {
    let dir = inputs(&[]);
    for case in cases("bytes") {
        if !case["fallback"].is_null() {
            continue;
        }
        let hex = text(&case, "hex");
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
            .collect();
        let label = case["label"].as_str().unwrap_or("auto");

        let (_, stdout, stderr) = run(&dir, &["--encoding", label, "html"], &bytes);

        let expected = format!("{}\n", text(&case["expected"], "text"));
        assert_eq!(stdout, expected, "{}: {stderr}", case["id"]);
    }
}

#[test]
fn test_shared_selector_cases() {
    let dir = inputs(&[]);
    for case in cases("select") {
        let args = ["-a", "id", text(&case, "selector")];

        let (code, stdout, stderr) = run(&dir, &args, text(&case, "html").as_bytes());

        match case["expected"].as_array() {
            None => assert_eq!(code, 2, "{}: {stderr}", case["id"]),
            Some(ids) => {
                let expected: String = ids
                    .iter()
                    .flat_map(|id| {
                        [
                            id.as_str().expect("id"),
                            "
",
                        ]
                    })
                    .collect();
                assert_eq!(stdout, expected, "{}: {stderr}", case["id"]);
            }
        }
    }
}
