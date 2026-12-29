//! Parallel batch parsing using Rayon.
//!
//! This module provides functions for parsing multiple HTML documents in parallel,
//! utilizing all available CPU cores for maximum throughput.

use rayon::prelude::*;

#[cfg(feature = "encoding")]
use crate::{DecodeOptions, EncodingReport};
use crate::{ParseResult, Soup, SoupConfig};

fn batch_span(documents: usize) -> tracing::span::EnteredSpan {
    let span = tracing::debug_span!("parse_batch", documents).entered();
    tracing::debug!("parsing batch");
    span
}

/// Parses multiple HTML documents in parallel.
///
/// Uses Rayon's work-stealing scheduler. Every input gets its own result, in input order, so a
/// document that fails to parse is reported as such and does not affect the others.
///
/// # Performance
///
/// Expected speedup is near-linear with the number of CPU cores (e.g., 3.5-4x
/// on a 4-core system). For small documents or small batches, the overhead of
/// parallelization may outweigh the benefits.
///
/// # Examples
///
/// ```rust
/// # #[cfg(feature = "parallel")]
/// # fn example() {
/// use scrape_core::{SoupConfig, parallel::parse_batch_with_config};
///
/// let config = SoupConfig::builder().max_depth(4).build();
/// let documents = ["<div>Doc 1</div>", "<div><div><div><div>too deep</div></div></div></div>"];
///
/// let results = parse_batch_with_config(&documents, &config);
///
/// assert_eq!(results.len(), 2);
/// assert!(results[0].is_ok());
/// assert!(results[1].is_err());
/// # }
/// ```
#[must_use]
pub fn parse_batch_with_config(documents: &[&str], config: &SoupConfig) -> Vec<ParseResult<Soup>> {
    let _span = batch_span(documents.len());
    documents.par_iter().map(|html| Soup::parse_with_config(html, config.clone())).collect()
}

/// Decodes and parses multiple documents in parallel.
///
/// Like [`parse_batch_with_config`], on bytes: every document gets its own result, in input order,
/// and its own encoding, chosen as in [`Soup::parse_bytes`] with the same `options`.
///
/// # Examples
///
/// ```rust
/// # #[cfg(all(feature = "parallel", feature = "encoding"))]
/// # fn example() {
/// use scrape_core::{DecodeOptions, SoupConfig, parallel::parse_batch_bytes};
///
/// let documents: [&[u8]; 2] = [b"<meta charset=windows-1251><p>\xcf</p>", b"<p>\xe9</p>"];
///
/// let results = parse_batch_bytes(&documents, &DecodeOptions::new(), &SoupConfig::default());
///
/// let names: Vec<_> = results.into_iter().flatten().map(|(_, report)| report.name).collect();
/// assert_eq!(names, ["windows-1251", "windows-1252"]);
/// # }
/// ```
#[cfg(feature = "encoding")]
#[must_use]
pub fn parse_batch_bytes(
    documents: &[&[u8]],
    options: &DecodeOptions<'_>,
    config: &SoupConfig,
) -> Vec<ParseResult<(Soup, EncodingReport)>> {
    let _span = batch_span(documents.len());
    documents.par_iter().map(|bytes| Soup::parse_bytes(bytes, options, config.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_all(documents: &[&str]) -> Vec<Soup> {
        parse_batch_with_config(documents, &SoupConfig::default())
            .into_iter()
            .map(Result::unwrap)
            .collect()
    }

    #[test]
    fn test_parse_batch_basic() {
        let docs = vec!["<div>A</div>", "<div>B</div>", "<div>C</div>"];

        let results = parse_all(&docs);
        assert_eq!(results.len(), 3);

        let texts: Vec<_> =
            results.iter().map(|soup| soup.find("div").unwrap().unwrap().text()).collect();

        assert_eq!(texts, vec!["A", "B", "C"]);
    }

    #[test]
    fn test_parse_batch_order_preserved() {
        let docs: Vec<_> = (0..100).map(|i| format!("<div>{i}</div>")).collect();
        let refs: Vec<_> = docs.iter().map(String::as_str).collect();

        let results = parse_all(&refs);
        assert_eq!(results.len(), 100);

        for (i, soup) in results.iter().enumerate() {
            let div = soup.find("div").unwrap().unwrap();
            assert_eq!(div.text(), i.to_string());
        }
    }

    #[test]
    fn test_parse_batch_with_config_preserves_whitespace() {
        let config = SoupConfig::builder().preserve_whitespace(true).build();

        let docs = vec!["<div>  Space  </div>", "<div>  More  </div>"];

        let results = parse_batch_with_config(&docs, &config);
        assert_eq!(results.len(), 2);

        for soup in results.into_iter().map(Result::unwrap) {
            let text = soup.find("div").unwrap().unwrap().text();
            assert!(text.contains("  "));
        }
    }

    #[test]
    fn test_parse_batch_with_config_max_depth() {
        let config = SoupConfig::builder().max_depth(2).build();

        let docs = vec!["<div><div><div>Deep</div></div></div>", "<div><div>Shallow</div></div>"];

        let results = parse_batch_with_config(&docs, &config);
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_parse_batch_empty() {
        let docs: Vec<&str> = vec![];
        let results = parse_all(&docs);
        assert!(results.is_empty());
    }

    #[test]
    fn test_parse_batch_single_document() {
        let docs = vec!["<div>Single</div>"];
        let results = parse_all(&docs);
        assert_eq!(results.len(), 1);

        let text = results[0].find("div").unwrap().unwrap().text();
        assert_eq!(text, "Single");
    }

    #[test]
    fn test_parse_batch_complex_documents() {
        let docs = vec![
            r#"<html><head><title>Page 1</title></head><body><div id="content">Content 1</div></body></html>"#,
            r#"<html><head><title>Page 2</title></head><body><div id="content">Content 2</div></body></html>"#,
            r#"<html><head><title>Page 3</title></head><body><div id="content">Content 3</div></body></html>"#,
        ];

        let results = parse_all(&docs);
        assert_eq!(results.len(), 3);

        for (i, soup) in results.iter().enumerate() {
            let title = soup.find("title").unwrap().unwrap().text();
            assert_eq!(title, format!("Page {}", i + 1));

            let content = soup.find("#content").unwrap().unwrap().text();
            assert_eq!(content, format!("Content {}", i + 1));
        }
    }

    #[test]
    fn test_parse_batch_large_batch() {
        let docs: Vec<_> = (0..1000).map(|i| format!("<div id='item-{i}'>{i}</div>")).collect();
        let refs: Vec<_> = docs.iter().map(String::as_str).collect();

        let results = parse_all(&refs);
        assert_eq!(results.len(), 1000);

        for (i, soup) in results.iter().enumerate() {
            let div = soup.find("div").unwrap().unwrap();
            assert_eq!(div.text(), i.to_string());
            assert_eq!(div.get("id"), Some(format!("item-{i}").as_str()));
        }
    }

    #[test]
    fn test_parse_batch_with_malformed_html() {
        let docs = vec![
            "<div>Valid</div>",
            "<div>Unclosed",
            "<div><div><div>Deep</div></div></div>",
            "<!DOCTYPE html><html><body>Full</body></html>",
            "",
        ];

        let results = parse_all(&docs);
        assert_eq!(results.len(), 5);

        assert!(results[0].find("div").unwrap().is_some());
        assert!(results[1].find("div").unwrap().is_some());
        assert!(results[2].find("div").unwrap().is_some());
        assert!(results[3].find("body").unwrap().is_some());
    }

    #[test]
    fn test_parse_batch_memory_stress() {
        let large_doc = format!("<div>{}</div>", "x".repeat(100_000));
        let docs: Vec<_> = (0..100).map(|_| large_doc.as_str()).collect();

        let results = parse_all(&docs);
        assert_eq!(results.len(), 100);

        for soup in &results {
            let div = soup.find("div").unwrap().unwrap();
            assert_eq!(div.text().len(), 100_000);
        }
    }

    #[test]
    fn test_parse_batch_concurrent_calls() {
        use std::{sync::Arc, thread};

        let docs = Arc::new(vec!["<div>1</div>", "<div>2</div>", "<div>3</div>"]);

        let handles: Vec<_> = (0..4)
            .map(|_| {
                let docs_clone = Arc::clone(&docs);
                thread::spawn(move || parse_all(&docs_clone))
            })
            .collect();

        for handle in handles {
            let results = handle.join().unwrap();
            assert_eq!(results.len(), 3);
        }
    }

    #[test]
    fn test_parse_batch_unicode_content() {
        let docs = vec![
            "<div>Hello 世界</div>",
            "<div>Привет мир</div>",
            "<div>مرحبا بالعالم</div>",
            "<div>🌍🌎🌏</div>",
        ];

        let results = parse_all(&docs);
        assert_eq!(results.len(), 4);

        assert_eq!(results[0].find("div").unwrap().unwrap().text(), "Hello 世界");
        assert_eq!(results[1].find("div").unwrap().unwrap().text(), "Привет мир");
        assert_eq!(results[2].find("div").unwrap().unwrap().text(), "مرحبا بالعالم");
        assert_eq!(results[3].find("div").unwrap().unwrap().text(), "🌍🌎🌏");
    }

    #[test]
    fn test_parse_batch_mixed_document_sizes() {
        let small = "<div>Small</div>";
        let medium = format!("<div>{}</div>", "Medium ".repeat(1000));
        let large = format!("<div>{}</div>", "Large ".repeat(10_000));
        let tiny = "<p>Tiny</p>";

        let docs = vec![small, medium.as_str(), large.as_str(), tiny];

        let results = parse_all(&docs);
        assert_eq!(results.len(), 4);

        assert_eq!(results[0].find("div").unwrap().unwrap().text(), "Small");
        assert!(results[1].find("div").unwrap().unwrap().text().len() > 5000);
        assert!(results[2].find("div").unwrap().unwrap().text().len() > 50_000);
        assert_eq!(results[3].find("p").unwrap().unwrap().text(), "Tiny");
    }
}
