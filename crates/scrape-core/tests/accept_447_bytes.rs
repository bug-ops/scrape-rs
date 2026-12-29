//! Acceptance tests for #446: fragment and batch parsing of bytes.

#![cfg(all(feature = "encoding", feature = "parallel"))]

use scrape_core::{DecodeOptions, Soup, SoupConfig, parallel::parse_batch_bytes};

const CYRILLIC: &[u8] = b"<p>\xcf\xf0</p>";

#[test]
fn test_parse_fragment_bytes_equals_decode_then_parse() {
    let options = DecodeOptions::new().label("windows-1251");
    let (soup, report) =
        Soup::parse_fragment_bytes(CYRILLIC, &options, "body", SoupConfig::default())
            .expect("parse");
    let (_, expected) =
        Soup::parse_bytes(CYRILLIC, &options, SoupConfig::default()).expect("parse");
    assert_eq!(report, expected);
    assert_eq!(soup.text(), "\u{41f}\u{440}");
}

#[test]
fn test_parse_fragment_bytes_uses_the_context_element() {
    let (soup, _) = Soup::parse_fragment_bytes(
        b"<tr><td>c</td></tr>",
        &DecodeOptions::new(),
        "tbody",
        SoupConfig::default(),
    )
    .expect("parse");
    assert!(soup.find("td").expect("selector").is_some());
}

#[test]
fn test_parse_batch_bytes_keeps_order_and_decides_encoding_per_document() {
    let documents: [&[u8]; 3] =
        [b"<meta charset=windows-1251><p>\xcf</p>", "<p>\u{e9}</p>".as_bytes(), b"<p>\xe9</p>"];
    let results = parse_batch_bytes(&documents, &DecodeOptions::new(), &SoupConfig::default());
    let texts: Vec<_> = results
        .into_iter()
        .map(|result| {
            let (soup, report) = result.expect("parse");
            (soup.find("p").expect("selector").expect("p").text(), report.name)
        })
        .collect();
    assert_eq!(
        texts,
        [
            ("\u{41f}".to_owned(), "windows-1251"),
            ("\u{e9}".to_owned(), "UTF-8"),
            ("\u{e9}".to_owned(), "windows-1252"),
        ]
    );
}
