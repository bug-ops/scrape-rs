//! HTML extraction logic.

use std::collections::HashMap;

use anyhow::{Context, Result};
use scrape_core::{CompiledSelector, ParseError, Soup, SoupConfig, Tag};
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

/// The selectors of one run, compiled once and applied to every input.
#[derive(Debug)]
pub enum Query {
    /// The positional selector.
    Single(CompiledSelector),
    /// The `--select` selectors with their names.
    Named(Vec<(String, CompiledSelector)>),
}

impl Query {
    /// Compiles the positional selector.
    ///
    /// # Errors
    ///
    /// Returns an error if the selector is invalid.
    pub fn single(selector: &str) -> Result<Self> {
        CompiledSelector::compile(selector)
            .map(Self::Single)
            .with_context(|| format!("Invalid CSS selector '{selector}'"))
    }

    /// Compiles the `(name, selector)` pairs.
    ///
    /// # Errors
    ///
    /// Returns an error naming the first invalid selector.
    pub fn named(selectors: &[(String, String)]) -> Result<Self> {
        selectors
            .iter()
            .map(|(name, selector)| {
                let compiled = CompiledSelector::compile(selector)
                    .with_context(|| format!("Invalid CSS selector '{selector}' for '{name}'"))?;
                Ok((name.clone(), compiled))
            })
            .collect::<Result<_>>()
            .map(Self::Named)
    }
}

/// What a [`Query`] found in one input, in the shape of the query.
#[derive(Debug)]
pub enum Matches {
    /// Matches of the positional selector.
    Single(Vec<Extraction>),
    /// Matches by selector name.
    Named(HashMap<String, Vec<Extraction>>),
}

impl Matches {
    /// Whether no selector matched.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Single(results) => results.is_empty(),
            Self::Named(results) => results.values().all(Vec::is_empty),
        }
    }
}

/// A [`Query`] together with what to take from each element it matches.
#[derive(Debug)]
pub struct Extractor<'a> {
    /// The selectors to run.
    pub query: Query,
    /// Take this attribute instead of the text content.
    pub attribute: Option<&'a str>,
    /// Stop at the first match of each selector.
    pub first_only: bool,
    /// How much of each element to keep.
    pub capture: Capture,
}

impl Extractor<'_> {
    /// Parses `html` and runs the query over it.
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError`] if the document exceeds the parser limits.
    pub fn extract(&self, html: &str) -> Result<Matches, ParseError> {
        let soup = Soup::parse_with_config(html, SoupConfig::default())?;

        Ok(match &self.query {
            Query::Single(selector) => Matches::Single(self.extract_one(&soup, selector)),
            Query::Named(selectors) => Matches::Named(
                selectors
                    .iter()
                    .map(|(name, selector)| (name.clone(), self.extract_one(&soup, selector)))
                    .collect(),
            ),
        })
    }

    fn extract_one(&self, soup: &Soup, selector: &CompiledSelector) -> Vec<Extraction> {
        let tags = if self.first_only {
            soup.find_compiled(selector).into_iter().collect()
        } else {
            soup.select_compiled(selector)
        };

        tags.into_iter().map(|tag| to_extraction(&tag, self.attribute, self.capture)).collect()
    }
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

    fn extract(
        html: &str,
        selector: &str,
        attribute: Option<&str>,
        first_only: bool,
        capture: Capture,
    ) -> Result<Vec<Extraction>> {
        let extractor =
            Extractor { query: Query::single(selector)?, attribute, first_only, capture };
        match extractor.extract(html)? {
            Matches::Single(results) => Ok(results),
            Matches::Named(_) => unreachable!("a single query yields single matches"),
        }
    }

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
        let selectors = [("title".into(), "h1".into()), ("link".into(), "a".into())];
        let extractor = Extractor {
            query: Query::named(&selectors).unwrap(),
            attribute: None,
            first_only: false,
            capture: Capture::Text,
        };
        let matches = extractor.extract("<h1>Title</h1><a href=\"/\">Link</a>").unwrap();

        let Matches::Named(results) = matches else { panic!("expected named matches") };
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

    #[test]
    fn test_extract_reports_exceeded_depth() {
        let extractor = Extractor {
            query: Query::single("div").unwrap(),
            attribute: None,
            first_only: false,
            capture: Capture::Text,
        };

        let error = extractor.extract(&"<div>".repeat(600)).unwrap_err();

        assert!(matches!(error, ParseError::MaxDepthExceeded { .. }), "{error:?}");
    }

    #[test]
    fn test_matches_are_empty_only_without_any_match() {
        let hit = || vec![Extraction { text: String::new(), attrs: None, html: None }];

        assert!(Matches::Single(Vec::new()).is_empty());
        assert!(!Matches::Single(hit()).is_empty());
        assert!(Matches::Named([("a".into(), Vec::new())].into()).is_empty());
        assert!(!Matches::Named([("a".into(), Vec::new()), ("b".into(), hit())].into()).is_empty());
    }
}
