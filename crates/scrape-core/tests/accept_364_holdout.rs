//! Holdout acceptance tests for #364.

#![cfg(feature = "encoding")]
use scrape_core::{DecodeOptions, Soup, SoupConfig};

#[test]
fn test_arbitrary_bytes_and_labels_never_panic() {
    let inputs: [&[u8]; 6] = [
        b"\xff\xfe\x00",
        b"\xfe\xff",
        b"<meta charset=",
        b"<meta charset=\"",
        b"\x00<\x80>",
        b"<!--",
    ];
    for input in inputs {
        for label in ["utf-16", "replacement", "gb18030", "", "\u{fffd}"] {
            let _ = Soup::parse_bytes(
                input,
                &DecodeOptions::new().label(label).fallback(label),
                SoupConfig::default(),
            );
        }
    }
}

#[test]
fn test_empty_input_matches_string_parsing() {
    let bytes = Soup::parse_bytes(b"", &DecodeOptions::new(), SoupConfig::default());
    let text = Soup::parse_with_config("", SoupConfig::default());

    assert_eq!(bytes.is_err(), text.is_err());
    if let Ok((_, report)) = bytes {
        assert_eq!(report.name, "UTF-8");
    }
}

#[test]
fn test_original_charset_attribute_is_kept() {
    let (soup, _) = Soup::parse_bytes(
        b"<meta charset=windows-1251><p>x",
        &DecodeOptions::new(),
        SoupConfig::default(),
    )
    .expect("parse");
    let meta = soup.find("meta").expect("selector").expect("meta");

    assert_eq!(meta.get("charset"), Some("windows-1251"));
}
