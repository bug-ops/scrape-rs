//! HTML extraction logic.

use anyhow::{Context, Result};
use scrape_core::{Attributes, CompiledSelector, ParseError, Soup, SoupConfig, Tag};
use serde::{Serialize, Serializer};

use crate::args::{NamedSelector, OutputFormat};

/// The attributes of an element, serialized as a map in source order.
#[derive(Debug, Clone, Default)]
pub struct OrderedAttributes(pub Attributes);

impl Serialize for OrderedAttributes {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_map(&self.0)
    }
}

/// Result of extracting data from HTML.
#[derive(Debug, Clone, Serialize)]
pub struct Extraction {
    // Field order is the key order of the JSON output.
    /// All attributes of the matched element.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<OrderedAttributes>,
    /// The outer HTML of the matched element.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    /// The text content or attribute value; `None` if the element lacks the attribute.
    pub text: Option<String>,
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

    /// Compiles the named selectors.
    ///
    /// # Errors
    ///
    /// Returns an error naming the first invalid selector.
    pub fn named(selectors: &[NamedSelector]) -> Result<Self> {
        selectors
            .iter()
            .map(|NamedSelector { name, selector }| {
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
    /// Matches by selector name, in the order the selectors were given.
    Named(Vec<(String, Vec<Extraction>)>),
}

impl Matches {
    /// Whether any selector matched an element that yields a value.
    pub fn has_value(&self) -> bool {
        let any = |results: &[Extraction]| results.iter().any(|e| e.text.is_some());
        match self {
            Self::Single(results) => any(results),
            Self::Named(results) => results.iter().any(|(_, results)| any(results)),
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
    let text = attribute.map_or_else(|| Some(tag.text()), |attr| tag.get(attr).map(str::to_string));
    let (attrs, html) = match capture {
        Capture::Text => (None, None),
        Capture::Markup => (tag.attrs().cloned().map(OrderedAttributes), Some(tag.outer_html())),
    };

    Extraction { attrs, html, text }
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
        assert_eq!(results[0].text.as_deref(), Some("Hello World"));
    }

    #[test]
    fn test_extract_attribute() {
        let html = "<a href=\"/page\">Link</a>";
        let results = extract(html, "a", Some("href"), false, Capture::Text).unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].text.as_deref(), Some("/page"));
    }

    #[test]
    fn test_extract_first_only() {
        let html = "<p>First</p><p>Second</p><p>Third</p>";
        let results = extract(html, "p", None, true, Capture::Text).unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].text.as_deref(), Some("First"));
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

    fn named(name: &str, selector: &str) -> NamedSelector {
        NamedSelector { name: name.into(), selector: selector.into() }
    }

    #[test]
    fn test_extract_named_keeps_the_given_order() {
        let selectors = [named("title", "h1"), named("link", "a")];
        let extractor = Extractor {
            query: Query::named(&selectors).unwrap(),
            attribute: None,
            first_only: false,
            capture: Capture::Text,
        };
        let matches = extractor.extract("<h1>Title</h1><a href=\"/\">Link</a>").unwrap();

        let Matches::Named(results) = matches else { panic!("expected named matches") };
        let found: Vec<_> = results
            .iter()
            .map(|(name, results)| (name.as_str(), results[0].text.as_deref()))
            .collect();
        assert_eq!(found, [("title", Some("Title")), ("link", Some("Link"))]);
    }

    #[test]
    fn test_extract_missing_attribute_has_no_value() {
        let results =
            extract("<a href=\"\">1</a><a>2</a>", "a", Some("href"), false, Capture::Text).unwrap();

        let values: Vec<_> = results.iter().map(|e| e.text.as_deref()).collect();
        assert_eq!(values, [Some(""), None]);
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
    fn test_matches_have_a_value_only_with_one() {
        let hit = |text| vec![Extraction { attrs: None, html: None, text }];
        let some = || hit(Some(String::new()));

        assert!(!Matches::Single(Vec::new()).has_value());
        assert!(!Matches::Single(hit(None)).has_value());
        assert!(Matches::Single(some()).has_value());
        assert!(!Matches::Named(vec![("a".into(), hit(None))]).has_value());
        assert!(Matches::Named(vec![("a".into(), Vec::new()), ("b".into(), some())]).has_value());
    }
}
