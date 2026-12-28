//! Acceptance runner for the shared text, byte and selector cases (#363, #364, #365, #370, #371).

#![cfg(feature = "encoding")]
#![expect(clippy::expect_used, reason = "a broken shared fixture must fail the test")]

use scrape_core::{DecodeOptions, EncodingSource, Soup, SoupConfig, TextOptions};
use serde::Deserialize;

const CASES: [&str; 2] = [
    include_str!("../../../tests/shared/io_cases.json"),
    include_str!("../../../tests/shared/io_cases_holdout.json"),
];

#[derive(Deserialize)]
struct Cases {
    text: Vec<Text>,
    bytes: Vec<Bytes>,
    select: Vec<Select>,
}

#[derive(Deserialize)]
struct Text {
    id: String,
    html: String,
    selector: Option<String>,
    separator: String,
    strip: bool,
    include_comments: bool,
    expected: String,
}

#[derive(Deserialize)]
struct Bytes {
    id: String,
    hex: String,
    label: Option<String>,
    fallback: Option<String>,
    expected: Decoded,
}

#[derive(Deserialize)]
struct Decoded {
    text: String,
    encoding: String,
    source: String,
    had_replacements: bool,
}

#[derive(Deserialize)]
struct Select {
    id: String,
    html: String,
    selector: String,
    expected: Option<Vec<String>>,
}

fn cases() -> Cases {
    let mut all = Cases { text: Vec::new(), bytes: Vec::new(), select: Vec::new() };
    for file in CASES {
        let cases: Cases = serde_json::from_str(file).expect("fixture");
        all.text.extend(cases.text);
        all.bytes.extend(cases.bytes);
        all.select.extend(cases.select);
    }
    all
}

#[test]
fn test_shared_text_cases() {
    for case in cases().text {
        let config = SoupConfig::builder().include_comments(case.include_comments).build();
        let soup = Soup::parse_with_config(&case.html, config).expect("parse");
        let options = TextOptions::new().separator(&case.separator).strip(case.strip);
        let actual = case.selector.as_ref().map_or_else(
            || soup.text_with(&options),
            |selector| soup.find(selector).expect("selector").expect("match").text_with(&options),
        );

        assert_eq!(actual, case.expected, "{}", case.id);
    }
}

#[test]
fn test_shared_byte_cases() {
    for case in cases().bytes {
        let bytes: Vec<u8> = (0..case.hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&case.hex[i..i + 2], 16).expect("hex"))
            .collect();
        let mut options = DecodeOptions::new();
        if let Some(label) = &case.label {
            options = options.label(label);
        }
        if let Some(fallback) = &case.fallback {
            options = options.fallback(fallback);
        }

        let (soup, report) =
            Soup::parse_bytes(&bytes, &options, SoupConfig::default()).expect("parse");
        let source = match report.source {
            EncodingSource::Bom => "bom",
            EncodingSource::Caller => "caller",
            EncodingSource::Meta => "meta",
            EncodingSource::Fallback => "fallback",
        };

        assert_eq!(soup.text(), case.expected.text, "{}", case.id);
        assert_eq!(report.name, case.expected.encoding, "{}", case.id);
        assert_eq!(source, case.expected.source, "{}", case.id);
        assert_eq!(report.had_replacements, case.expected.had_replacements, "{}", case.id);
    }
}

#[test]
fn test_shared_selector_cases() {
    for case in cases().select {
        let soup = Soup::parse(&case.html);
        let actual = soup.find_all(&case.selector).ok().map(|tags| {
            tags.iter().map(|tag| tag.get("id").unwrap_or("?").to_owned()).collect::<Vec<_>>()
        });

        assert_eq!(actual, case.expected, "{}", case.id);
    }
}
