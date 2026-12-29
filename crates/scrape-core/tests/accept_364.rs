//! Acceptance tests for #364: byte input with encoding detection.

#![cfg(feature = "encoding")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use scrape_core::{DecodeOptions, EncodingSource, Soup, SoupConfig};

const CYRILLIC: &[u8] = b"<meta charset=\"windows-1251\"><h1>\xcf\xf0\xe8\xe2\xe5\xf2</h1>";

fn decode(
    bytes: &[u8],
    options: &DecodeOptions<'_>,
) -> (String, &'static str, EncodingSource, bool) {
    let (soup, report) = Soup::parse_bytes(bytes, options, SoupConfig::default()).expect("parse");
    (soup.text(), report.name, report.source, report.had_replacements)
}

#[test]
fn test_windows_1251_meta() {
    let got = decode(CYRILLIC, &DecodeOptions::new());

    assert_eq!(got, ("Привет".to_owned(), "windows-1251", EncodingSource::Meta, false));
}

#[test]
fn test_bom_beats_label_and_label_beats_meta() {
    let bom = decode(b"\xef\xbb\xbf<p>x", &DecodeOptions::new().label("windows-1251"));
    assert_eq!(bom, ("x".to_owned(), "UTF-8", EncodingSource::Bom, false));

    let label = decode(CYRILLIC, &DecodeOptions::new().label("koi8-r"));
    assert_eq!((label.1, label.2), ("KOI8-R", EncodingSource::Caller));
}

#[test]
fn test_fallback_is_utf8_when_valid_else_windows_1252() {
    let utf8 = decode("<p>é".as_bytes(), &DecodeOptions::new());
    assert_eq!(utf8, ("é".to_owned(), "UTF-8", EncodingSource::Fallback, false));

    let latin = decode(b"<p>caf\xe9", &DecodeOptions::new());
    assert_eq!(latin, ("café".to_owned(), "windows-1252", EncodingSource::Fallback, false));
}

#[test]
fn test_malformed_input_is_replaced_and_reported() {
    let got = decode(b"<p>a\xffb", &DecodeOptions::new().label("utf-8"));

    assert_eq!(got, ("a\u{fffd}b".to_owned(), "UTF-8", EncodingSource::Caller, true));
}

#[test]
fn test_parse_bytes_fails_as_string_parsing_does() {
    let config = SoupConfig::builder().max_depth(2).build();

    let bytes = Soup::parse_bytes(b"<div><div><div>", &DecodeOptions::new(), config.clone());
    let text = Soup::parse_with_config("<div><div><div>", config);

    assert_eq!(bytes.err().map(|e| e.to_string()), text.err().map(|e| e.to_string()));
}
