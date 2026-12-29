//! Selectors of the element, text and end tag handlers.
//!
//! `lol_html` compares attribute values as written in the source, the DOM query engine compares
//! decoded ones. A selector that compares a value is therefore widened with candidate selectors
//! for the elements whose source form can differ from the decoded one, and each element it
//! reaches is verified with the DOM query engine.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use lol_html::{Selector, send::Element};

use super::{StreamingFailure, attribute_value};
use crate::{
    Attributes, Building, DocumentImpl, Error, Result,
    query::{CompiledSelector, matches_selector},
};

/// Characters that make a value in the source differ from the value the DOM holds.
const REWRITTEN_BY_DECODING: [char; 3] = ['&', '\r', '\0'];

/// A selector as `lol_html` matches it, and how to confirm what it matched.
pub struct StreamingSelector {
    pub(super) matched: Selector,
    /// Present if `matched` can reach elements that the source selector does not select.
    pub(super) verification: Option<Verification>,
}

/// The source selector, run by the DOM query engine on one element at a time.
pub struct Verification {
    selector: CompiledSelector,
    /// Every attribute the selector looks at, and whether it compares the value.
    attributes: BTreeMap<String, bool>,
}

fn parse(selector: &str, source: &str) -> Result<Selector> {
    selector.parse().map_err(|e| Error::Streaming(StreamingFailure::selector(source, e)))
}

fn identifier(name: &str) -> String {
    fmt::from_fn(|f| cssparser::serialize_identifier(name, f)).to_string()
}

impl StreamingSelector {
    pub(super) fn parse(source: &str) -> Result<Self> {
        // Before `lol_html` sees it: its parser recurses as deep as the selector nests, and this
        // one refuses deep nesting.
        let selector = CompiledSelector::compile(source)
            .map_err(|e| Error::Streaming(StreamingFailure::invalid_selector(source, e)))?;
        if selector.depends_on_tree() {
            return Err(Error::Streaming(StreamingFailure::tree_dependent_selector(source)));
        }
        let matched = parse(source, source)?;

        let mut attributes = BTreeMap::new();
        let mut candidates = BTreeSet::new();
        for used in selector.attribute_uses() {
            *attributes.entry(used.name.to_owned()).or_insert(false) |= used.compares_value;
            if used.compares_value {
                // The type of the list member keeps `lol_html` from holding other tags.
                let element = used.element.map_or_default(identifier);
                let name = identifier(used.name);
                // A character reference, and a carriage return, which is read as a line feed.
                for fragment in ["&", "\\d "] {
                    candidates.insert(format!("{element}[{name}*=\"{fragment}\"]"));
                }
            }
        }
        if candidates.is_empty() {
            return Ok(Self { matched, verification: None });
        }

        // The source selector comes last, because CSS may close it at the end of the input.
        let widened: Vec<&str> = candidates.iter().map(String::as_str).chain([source]).collect();
        Ok(Self {
            matched: parse(&widened.join(","), source)?,
            verification: Some(Verification { selector, attributes }),
        })
    }
}

impl Verification {
    /// Whether the source selector matches `element`, which `lol_html` has matched.
    pub(super) fn holds(&self, element: &Element<'_, '_>) -> bool {
        let mut differs = false;
        let written: Vec<(&String, String)> = self
            .attributes
            .iter()
            .filter_map(|(name, &compared)| {
                let value = element.get_attribute(name)?;
                differs |= compared && value.contains(REWRITTEN_BY_DECODING);
                Some((name, value))
            })
            .collect();
        // No candidate can have matched, so the source selector did.
        if !differs {
            return true;
        }

        let mut attributes = Attributes::with_capacity(written.len());
        for (name, value) in written {
            attributes.push_absent(name.clone(), attribute_value::decode(value));
        }
        let mut document = DocumentImpl::<Building>::with_capacity(1);
        let id = document.create_element(element.tag_name(), attributes);
        document.set_root(id);
        matches_selector(&document.build(), id, self.selector.selector_list())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verified(selector: &str) -> bool {
        StreamingSelector::parse(selector).expect(selector).verification.is_some()
    }

    #[test]
    fn test_only_a_compared_value_needs_verification() {
        for selector in ["a.x", "#main", "p[title=x]", "a:not([href^='/'])", "a, b[c~=d]"] {
            assert!(verified(selector), "{selector}");
        }
        for selector in ["a", "*", "a[href]", "a:not([href])", "p:not(b)"] {
            assert!(!verified(selector), "{selector}");
        }
    }

    #[test]
    fn test_deeply_nested_selector_is_refused() {
        // `lol_html` parses without a nesting limit and would overflow the stack.
        let selector = ":not(".repeat(100_000);

        assert!(StreamingSelector::parse(&selector).is_err());
    }

    #[test]
    fn test_names_that_need_escaping_survive_widening() {
        for selector in [r"a\.b[c\:d=e]", r"[\31 23=x]", r".\31 0", "p[title=\"x", "é[à=ü]"] {
            assert!(verified(selector), "{selector}");
        }
    }
}
