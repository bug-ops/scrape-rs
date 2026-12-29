//! Selectors of the element, text and end tag handlers.
//!
//! `lol_html` compares attribute values as written in the source, the DOM query engine compares
//! decoded ones. A selector that compares a value is therefore widened with candidate selectors
//! for the elements whose source form can differ from the decoded one, and each element it
//! reaches is verified with the DOM query engine. A selector reads only its own attributes while
//! decoding changes none that it compares. Otherwise the verifications of one stream share
//! [`StartTags`], so that a start tag is decoded once however many selectors reach it.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::{Mutex, PoisonError},
};

use lol_html::{Selector, send::Element};

use super::{StreamingFailure, attribute_value};
use crate::{
    Attributes, Building, DocumentImpl, Error, NodeId, Queryable, Result,
    query::{Comparison, CompiledSelector, matches_selector},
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
    /// Whether a candidate also reaches values that decoding leaves as they are.
    reaches_unrewritten: bool,
}

/// The decoded start tag that the verifications of one stream share.
pub(super) struct StartTags {
    /// Every attribute a verification looks at.
    attributes: BTreeSet<String>,
    /// The last start tag that was decoded, by its position in the input.
    last: Option<(usize, DecodedTag)>,
}

/// An element with decoded values, alone in a document.
struct DecodedTag {
    document: DocumentImpl<Queryable>,
    id: NodeId,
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
        let mut reaches_unrewritten = false;
        for used in selector.attribute_uses() {
            *attributes.entry(used.name.to_owned()).or_insert(false) |=
                used.comparison != Comparison::Presence;
            // The type of the list member keeps `lol_html` from holding other tags.
            let element = || used.element.map_or_default(identifier);
            match used.comparison {
                Comparison::Presence => {}
                Comparison::Value => {
                    let (element, name) = (element(), identifier(used.name));
                    // A character reference, and a carriage return, which is read as a line feed.
                    for fragment in ["&", "\\d "] {
                        candidates.insert(format!("{element}[{name}*=\"{fragment}\"]"));
                    }
                }
                // A NUL is read as U+FFFD, and no CSS string can name it, so every value is a
                // candidate.
                Comparison::ReplacementValue => {
                    reaches_unrewritten = true;
                    candidates.insert(format!("{}[{}]", element(), identifier(used.name)));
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
            verification: Some(Verification { selector, attributes, reaches_unrewritten }),
        })
    }
}

impl Verification {
    /// Whether the source selector matches `element`, which `lol_html` has matched.
    pub(super) fn matches(&self, element: &Element<'_, '_>, start_tags: &Mutex<StartTags>) -> bool {
        self.holds_as_written(element)
            || start_tags.lock().unwrap_or_else(PoisonError::into_inner).matches(self, element)
    }

    /// Whether no compared value changes by decoding, so that no candidate can have matched and
    /// what `lol_html` matched does match. Reads only the attributes of this selector.
    fn holds_as_written(&self, element: &Element<'_, '_>) -> bool {
        !self.reaches_unrewritten
            && !self.attributes.iter().any(|(name, &compared)| {
                compared
                    && element
                        .get_attribute(name)
                        .is_some_and(|value| value.contains(REWRITTEN_BY_DECODING))
            })
    }
}

impl StartTags {
    /// Prepares for the start tags that `verifications` will be asked about.
    pub(super) fn new<'a>(verifications: impl Iterator<Item = &'a Verification>) -> Self {
        let attributes = verifications
            .flat_map(|verification| verification.attributes.keys().cloned())
            .collect();
        Self { attributes, last: None }
    }

    /// Frees the decoded start tag, which the memory limit does not count. All verifications of
    /// a start tag run within one `write`, so none is lost by doing this between calls.
    pub(super) fn forget(&mut self) {
        self.last = None;
    }

    #[cfg(test)]
    pub(super) const fn is_empty(&self) -> bool {
        self.last.is_none()
    }

    fn matches(&mut self, verification: &Verification, element: &Element<'_, '_>) -> bool {
        let position = element.source_location().bytes().start;
        let (_, tag) = match &mut self.last {
            Some(last) if last.0 == position => last,
            last => last.insert((position, DecodedTag::read(element, &self.attributes))),
        };
        matches_selector(&tag.document, tag.id, verification.selector.selector_list())
    }
}

impl DecodedTag {
    fn read(element: &Element<'_, '_>, looked_at: &BTreeSet<String>) -> Self {
        let mut attributes = Attributes::default();
        for attribute in element.attributes() {
            let name = attribute.name();
            // Of duplicate names the first one counts, as for `get_attribute`.
            if looked_at.contains(&name) && attributes.get(&name).is_none() {
                attributes.push_absent(name, attribute_value::decode(attribute.value()));
            }
        }
        let mut document = DocumentImpl::<Building>::with_capacity(1);
        let id = document.create_element(element.tag_name(), attributes);
        document.set_root(id);
        Self { document: document.build(), id }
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
        for (selector, expected) in [(".x", false), (r".x\0 y", true), (r#"p[a^="\FFFD"]"#, true)] {
            let parsed = StreamingSelector::parse(selector).expect(selector);
            let verification = parsed.verification.expect(selector);
            assert_eq!(verification.reaches_unrewritten, expected, "{selector}");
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

    #[test]
    fn test_registrations_that_share_a_start_tag_agree_with_the_document() {
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };

        use crate::{Soup, StreamingSoup};

        const HTML: &str = concat!(
            r#"<p class="a&#32;b" id="x&#49;" title="A &amp; B">1</p>"#,
            "<p class=\"c\0d\" id=\"y\0\" data-v=\"&#47;z\">2</p>",
            r#"<p class="a" title="A & B">3</p>"#,
            // Of duplicate names the first one counts.
            r#"<p class="&#97;" class="no" title="A &amp; B" title="no">4</p>"#,
        );
        let selectors = [
            ".a",
            "p.b",
            "#x1",
            "#y\u{FFFD}",
            ".c\u{FFFD}d",
            r#"[title="A & B"]"#,
            r#"p[data-v^="/"]"#,
            r#"p:not([title*="&"])"#,
        ];

        let mut streaming = StreamingSoup::new();
        let counts: Vec<_> = selectors
            .iter()
            .map(|selector| {
                let count = Arc::new(AtomicUsize::new(0));
                let sink = Arc::clone(&count);
                streaming
                    .on_element(selector, move |_| {
                        sink.fetch_add(1, Ordering::Relaxed);
                        Ok(())
                    })
                    .expect(selector);
                count
            })
            .collect();
        let mut processor = streaming.start();
        processor.write(HTML.as_bytes()).expect("write");
        processor.end().expect("end");

        let soup = Soup::parse(HTML);
        for (selector, count) in selectors.iter().zip(counts) {
            let expected = soup.find_all(selector).expect(selector).len();
            assert!(expected > 0, "{selector}");
            assert_eq!(count.load(Ordering::Relaxed), expected, "{selector}");
        }
    }
}
