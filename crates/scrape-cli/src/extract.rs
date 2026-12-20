//! HTML extraction logic.

use std::collections::HashMap;

use anyhow::{Context, Result};
use scrape_core::{Soup, Tag, query::QueryResult};
use serde::Serialize;

use crate::args::OutputFormat;

/// Result of extracting data from HTML.
#[derive(Debug, Clone, Serialize)]
pub struct Extraction {
    /// The text content (or attribute value).
    pub text: String,
    /// All attributes of the matched element.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<HashMap<String, String>>,
    /// The outer HTML of the matched element.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
}

/// How much of a matched element an [`Extraction`] carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capture {
    /// Only the text or attribute value.
    Text,
    /// Also the attributes and outer HTML.
    Markup,
}

impl From<OutputFormat> for Capture {
    fn from(format: OutputFormat) -> Self {
        match format {
            OutputFormat::Json | OutputFormat::Html => Self::Markup,
            OutputFormat::Text | OutputFormat::Csv => Self::Text,
        }
    }
}

/// Extract data from HTML using a CSS selector.
///
/// # Errors
///
/// Returns an error if the selector is invalid.
pub fn extract(
    html: &str,
    selector: &str,
    attribute: Option<&str>,
    first_only: bool,
    capture: Capture,
) -> Result<Vec<Extraction>> {
    extract_from(&Soup::parse(html), selector, attribute, first_only, capture)
        .context("Invalid CSS selector")
}

/// Extract multiple named selectors from HTML.
///
/// # Errors
///
/// Returns an error if any selector is invalid.
pub fn extract_named(
    html: &str,
    selectors: &[(String, String)],
    attribute: Option<&str>,
    first_only: bool,
    capture: Capture,
) -> Result<HashMap<String, Vec<Extraction>>> {
    let soup = Soup::parse(html);

    selectors
        .iter()
        .map(|(name, selector)| {
            let extractions = extract_from(&soup, selector, attribute, first_only, capture)
                .with_context(|| format!("Invalid CSS selector for '{name}'"))?;
            Ok((name.clone(), extractions))
        })
        .collect()
}

fn extract_from(
    soup: &Soup,
    selector: &str,
    attribute: Option<&str>,
    first_only: bool,
    capture: Capture,
) -> QueryResult<Vec<Extraction>> {
    let tags = if first_only {
        soup.find(selector)?.into_iter().collect()
    } else {
        soup.find_all(selector)?
    };

    Ok(tags.into_iter().map(|tag| to_extraction(&tag, attribute, capture)).collect())
}

fn to_extraction(tag: &Tag<'_>, attribute: Option<&str>, capture: Capture) -> Extraction {
    let text =
        attribute.map_or_else(|| tag.text(), |attr| tag.get(attr).map_or_default(str::to_string));
    let (attrs, html) = match capture {
        Capture::Text => (None, None),
        Capture::Markup => (tag.attrs().cloned(), Some(tag.outer_html())),
    };

    Extraction { text, attrs, html }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_text() {
        let html = "<html><body><h1>Hello World</h1></body></html>";
        let results = extract(html, "h1", None, false, Capture::Text).unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].text, "Hello World");
    }

    #[test]
    fn test_extract_attribute() {
        let html = "<a href=\"/page\">Link</a>";
        let results = extract(html, "a", Some("href"), false, Capture::Text).unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].text, "/page");
    }

    #[test]
    fn test_extract_first_only() {
        let html = "<p>First</p><p>Second</p><p>Third</p>";
        let results = extract(html, "p", None, true, Capture::Text).unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].text, "First");
    }

    #[test]
    fn test_extract_with_html() {
        let html = "<div class=\"item\">Content</div>";
        let results = extract(html, "div", None, false, Capture::Markup).unwrap();

        assert_eq!(results.len(), 1);
        assert!(results[0].html.is_some());
        assert!(results[0].attrs.is_some());
    }

    #[test]
    fn test_extract_no_matches() {
        let html = "<div>Content</div>";
        let results = extract(html, "span", None, false, Capture::Text).unwrap();

        assert!(results.is_empty());
    }

    #[test]
    fn test_extract_named() {
        let html = "<h1>Title</h1><a href=\"/\">Link</a>";
        let selectors = vec![("title".into(), "h1".into()), ("link".into(), "a".into())];
        let results = extract_named(html, &selectors, None, false, Capture::Text).unwrap();

        assert_eq!(results.len(), 2);
        assert_eq!(results["title"][0].text, "Title");
        assert_eq!(results["link"][0].text, "Link");
    }

    #[test]
    fn test_extract_invalid_selector() {
        let html = "<div>Content</div>";
        let result = extract(html, "[[[", None, false, Capture::Text);

        assert!(result.is_err());
    }
}
