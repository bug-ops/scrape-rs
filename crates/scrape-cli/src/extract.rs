//! HTML extraction logic.

use anyhow::{Context, Result};
use scrape_core::{Attributes, CompiledSelector, ParseError, Soup, Tag, TextOptions};
use serde::{Serialize, Serializer};

use crate::{
    args::{NamedSelector, OutputFormat},
    input::Markup,
};

/// The attributes of an element, serialized as a map in source order.
#[derive(Debug, Clone, Default)]
pub struct OrderedAttributes(pub Attributes);

impl Serialize for OrderedAttributes {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_map(&self.0)
    }
}

/// An element as JSON output reports it.
#[derive(Debug, Clone, Serialize)]
pub struct Element {
    // Field order is the key order of the JSON output.
    /// All attributes of the matched element.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<OrderedAttributes>,
    /// The outer HTML of the matched element.
    pub html: String,
    /// The text content or attribute value; `None` if the element lacks the attribute.
    pub text: Option<String>,
}

/// What one matched element contributes to the output, as much as [`Capture`] asked for.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Extraction {
    /// The text content or attribute value; `None` if the element lacks the attribute.
    Value(Option<String>),
    /// Everything JSON output reports.
    Element(Element),
    /// The outer HTML; `None` if the element lacks the attribute.
    Fragment(Option<String>),
}

impl Extraction {
    /// What line based output prints for the element, `None` if it lacks the attribute.
    pub fn printed(&self) -> Option<&str> {
        match self {
            Self::Value(printed) | Self::Fragment(printed) => printed.as_deref(),
            Self::Element(element) => element.text.as_deref(),
        }
    }
}

/// Which variant of [`Extraction`] an output format needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capture {
    /// Text and CSV output.
    Value,
    /// JSON output.
    Element,
    /// HTML output.
    Fragment,
}

impl From<OutputFormat> for Capture {
    fn from(format: OutputFormat) -> Self {
        match format {
            OutputFormat::Text | OutputFormat::Csv => Self::Value,
            OutputFormat::Json => Self::Element,
            OutputFormat::Html => Self::Fragment,
        }
    }
}

/// Where the value of a matched element comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source<'a> {
    /// Its text content, joined as the options say.
    Text(TextOptions<'a>),
    /// The attribute of this name.
    Attribute(&'a str),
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
        let any = |results: &[Extraction]| results.iter().any(|e| e.printed().is_some());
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
    /// What the value of an element is.
    pub source: Source<'a>,
    /// Stop at the first match of each selector.
    pub first_only: bool,
    /// How much of each element to keep.
    pub capture: Capture,
}

impl Extractor<'_> {
    /// Parses `text` as `markup` and runs the query over it.
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError`] if the document exceeds the parser limits.
    pub fn extract(&self, markup: Markup, text: &str) -> Result<Matches, ParseError> {
        Ok(self.query_document(&markup.parse(text)?))
    }

    /// Runs the query over a parsed document.
    pub fn query_document(&self, soup: &Soup) -> Matches {
        match &self.query {
            Query::Single(selector) => Matches::Single(self.extract_one(soup, selector)),
            Query::Named(selectors) => Matches::Named(
                selectors
                    .iter()
                    .map(|(name, selector)| (name.clone(), self.extract_one(soup, selector)))
                    .collect(),
            ),
        }
    }

    fn extract_one(&self, soup: &Soup, selector: &CompiledSelector) -> Vec<Extraction> {
        let tags = if self.first_only {
            soup.find_compiled(selector).into_iter().collect()
        } else {
            soup.select_compiled(selector)
        };

        tags.into_iter().map(|tag| self.to_extraction(&tag)).collect()
    }

    fn to_extraction(&self, tag: &Tag<'_>) -> Extraction {
        match self.capture {
            Capture::Value => Extraction::Value(self.value(tag)),
            Capture::Element => Extraction::Element(Element {
                attrs: tag.attrs().cloned().map(OrderedAttributes),
                html: tag.outer_html(),
                text: self.value(tag),
            }),
            Capture::Fragment => {
                let has_value = match self.source {
                    Source::Text(_) => true,
                    Source::Attribute(name) => tag.get(name).is_some(),
                };
                Extraction::Fragment(has_value.then(|| tag.outer_html()))
            }
        }
    }

    fn value(&self, tag: &Tag<'_>) -> Option<String> {
        match self.source {
            // `text` is the faster path to the same result.
            Source::Text(options) if options == TextOptions::default() => Some(tag.text()),
            Source::Text(options) => Some(tag.text_with(&options)),
            Source::Attribute(name) => tag.get(name).map(str::to_string),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    fn extract(
        html: &str,
        selector: &str,
        attribute: Option<&str>,
        first_only: bool,
        capture: Capture,
    ) -> Result<Vec<Extraction>> {
        let source = attribute.map_or_else(|| Source::Text(TextOptions::new()), Source::Attribute);
        let extractor = Extractor { query: Query::single(selector)?, source, first_only, capture };
        match extractor.extract(Markup::Html, html)? {
            Matches::Single(results) => Ok(results),
            Matches::Named(_) => unreachable!("a single query yields single matches"),
        }
    }

    #[test]
    fn test_extract_text() {
        let html = "<html><body><h1>Hello World</h1></body></html>";
        let results = extract(html, "h1", None, false, Capture::Value).unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].printed(), Some("Hello World"));
    }

    #[test]
    fn test_extract_attribute() {
        let html = "<a href=\"/page\">Link</a>";
        let results = extract(html, "a", Some("href"), false, Capture::Value).unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].printed(), Some("/page"));
    }

    #[test]
    fn test_extract_first_only() {
        let html = "<p>First</p><p>Second</p><p>Third</p>";
        let results = extract(html, "p", None, true, Capture::Value).unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].printed(), Some("First"));
    }

    #[test]
    fn test_extract_with_html() {
        let html = "<div class=\"item\">Content</div>";
        let results = extract(html, "div", None, false, Capture::Element).unwrap();

        assert_eq!(results.len(), 1);
        let Extraction::Element(element) = &results[0] else { panic!("expected an element") };
        assert_eq!(element.html, "<div class=\"item\">Content</div>");
        assert!(element.attrs.is_some());
        assert_eq!(element.text.as_deref(), Some("Content"));
    }

    #[test]
    fn test_fragment_capture_takes_only_the_markup_of_elements_with_a_value() {
        let results =
            extract("<a href=x>1</a><a>2</a>", "a", Some("href"), false, Capture::Fragment)
                .unwrap();

        let values: Vec<_> = results.iter().map(Extraction::printed).collect();
        assert_eq!(values, [Some("<a href=\"x\">1</a>"), None]);
    }

    #[test]
    fn test_extract_no_matches() {
        let html = "<div>Content</div>";
        let results = extract(html, "span", None, false, Capture::Value).unwrap();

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
            source: Source::Text(TextOptions::new()),
            first_only: false,
            capture: Capture::Value,
        };
        let matches =
            extractor.extract(Markup::Html, "<h1>Title</h1><a href=\"/\">Link</a>").unwrap();

        let Matches::Named(results) = matches else { panic!("expected named matches") };
        let found: Vec<_> =
            results.iter().map(|(name, results)| (name.as_str(), results[0].printed())).collect();
        assert_eq!(found, [("title", Some("Title")), ("link", Some("Link"))]);
    }

    #[test]
    fn test_extract_missing_attribute_has_no_value() {
        let results =
            extract("<a href=\"\">1</a><a>2</a>", "a", Some("href"), false, Capture::Value)
                .unwrap();

        let values: Vec<_> = results.iter().map(Extraction::printed).collect();
        assert_eq!(values, [Some(""), None]);
    }

    #[test]
    fn test_extract_invalid_selector() {
        let html = "<div>Content</div>";
        let result = extract(html, "[[[", None, false, Capture::Value);

        assert!(result.is_err());
    }

    #[test]
    fn test_extract_reports_exceeded_depth() {
        let extractor = Extractor {
            query: Query::single("div").unwrap(),
            source: Source::Text(TextOptions::new()),
            first_only: false,
            capture: Capture::Value,
        };

        let error = extractor.extract(Markup::Html, &"<div>".repeat(600)).unwrap_err();

        assert_matches!(error, ParseError::MaxDepthExceeded { .. }, "{error:?}");
    }

    #[test]
    fn test_matches_have_a_value_only_with_one() {
        let hit = |value| vec![Extraction::Value(value)];
        let some = || hit(Some(String::new()));

        assert!(!Matches::Single(Vec::new()).has_value());
        assert!(!Matches::Single(hit(None)).has_value());
        assert!(Matches::Single(some()).has_value());
        assert!(!Matches::Named(vec![("a".into(), hit(None))]).has_value());
        assert!(Matches::Named(vec![("a".into(), Vec::new()), ("b".into(), some())]).has_value());
    }
}
