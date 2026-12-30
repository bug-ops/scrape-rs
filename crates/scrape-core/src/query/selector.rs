//! CSS selector parsing and matching via the `selectors` crate.
//!
//! This module provides integration with Mozilla's `selectors` crate for CSS selector
//! parsing and element matching. The key types are:
//!
//! - [`ScrapeSelector`] - Marker type implementing [`selectors::SelectorImpl`]
//! - [`ElementWrapper`] - Adapter implementing [`selectors::Element`] for our DOM

use std::{
    cell::Cell,
    fmt,
    hash::{Hash, Hasher},
    ops::Range,
};

use cssparser::{BasicParseErrorKind, ParseErrorKind, ToCss, Token};
use selectors::{
    Element, OpaqueElement, SelectorList,
    attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint},
    context::{MatchingForInvalidation, NeedsSelectorFlags, QuirksMode, SelectorCaches},
    matching::{ElementSelectorFlags, MatchingContext, MatchingMode},
    parser::{ParseRelative, Parser, Selector, SelectorImpl, SelectorParseErrorKind},
};

use super::{
    compiled::nested_selectors,
    error::{QueryError, QueryResult},
    filter::lists_class,
    matcher::{Matcher, names_another_type, needs_matcher_for_one},
    pseudo::{NonTSPseudoClass, is_link},
};
use crate::{
    SourcePosition, SourceSpan,
    dom::{Document, Namespace, NodeId, NodeKind},
};

macro_rules! css_newtype {
    ($(#[$meta:meta])* $name:ident, $normalize:expr, $to_css:expr) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Default, Hash)]
        pub struct $name(String);

        impl $name {
            /// The stored text, after the normalization of the concrete type.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                let normalize: fn(&str) -> String = $normalize;
                Self(normalize(s))
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl ToCss for $name {
            fn to_css<W>(&self, dest: &mut W) -> fmt::Result
            where
                W: fmt::Write,
            {
                let to_css: fn(&str, &mut W) -> fmt::Result = $to_css;
                to_css(&self.0, dest)
            }
        }

        impl precomputed_hash::PrecomputedHash for $name {
            #[expect(clippy::cast_possible_truncation, reason = "a hash may be truncated")]
            fn precomputed_hash(&self) -> u32 {
                use std::collections::hash_map::DefaultHasher;

                let mut hasher = DefaultHasher::new();
                self.0.hash(&mut hasher);
                hasher.finish() as u32
            }
        }
    };
}

css_newtype!(
    /// A case-preserving CSS string: attribute values, `#id` and `.class` identifiers.
    CssString,
    str::to_owned,
    |s, dest| cssparser::serialize_identifier(s, dest)
);

css_newtype!(
    /// A tag or attribute name, lowercased because HTML names are case-insensitive.
    CssLocalName,
    str::to_ascii_lowercase,
    |s, dest| dest.write_str(s)
);

/// Marker type for our selector implementation.
///
/// This type implements [`SelectorImpl`] to configure the selectors crate
/// for our DOM representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrapeSelector;

/// Pseudo-element variants (not supported for matching).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PseudoElement(!);

impl selectors::parser::PseudoElement for PseudoElement {}

impl ToCss for PseudoElement {
    fn to_css<W>(&self, _dest: &mut W) -> fmt::Result
    where
        W: fmt::Write,
    {
        match self.0 {}
    }
}

impl SelectorImpl for ScrapeSelector {
    type ExtraMatchingData<'a> = ();
    type AttrValue = CssString;
    type Identifier = CssString;
    type LocalName = CssLocalName;
    type NamespaceUrl = CssString;
    type NamespacePrefix = CssLocalName;
    type BorrowedLocalName = CssLocalName;
    type BorrowedNamespaceUrl = CssString;
    type NonTSPseudoClass = NonTSPseudoClass;
    type PseudoElement = PseudoElement;
}

/// Why the selector parser gave up.
#[derive(Debug)]
enum SelectorError {
    Syntax(SelectorParseErrorKind),
    EmptyContainsArgument,
}

impl From<SelectorParseErrorKind> for SelectorError {
    fn from(kind: SelectorParseErrorKind) -> Self {
        Self::Syntax(kind)
    }
}

fn unsupported() -> cssparser::ParseError<SelectorError> {
    cssparser::ParseError::custom(SelectorError::Syntax(
        SelectorParseErrorKind::UnsupportedPseudoClassOrElement,
    ))
}

/// Custom selector parser for our implementation.
struct SelectorParser<'s> {
    source: &'s str,
    /// The bytes of the name or argument that this parser refused itself.
    refused: Cell<Option<Range<usize>>>,
}

impl<'s> SelectorParser<'s> {
    fn new(source: &'s str) -> Self {
        Self { source, refused: Cell::new(None) }
    }

    /// Refuses `name` and remembers where it stands. A name written with escapes is not a slice
    /// of the source, and is then located like any other error.
    fn refuse(&self, name: &str) -> cssparser::ParseError<SelectorError> {
        self.refused.set(self.source.substr_range(name).map(Into::into));
        unsupported()
    }
}

impl Parser<'_> for SelectorParser<'_> {
    type Impl = ScrapeSelector;
    type Error = SelectorError;

    fn parse_nth_child_of(&self) -> bool {
        true
    }

    fn parse_is_and_where(&self) -> bool {
        true
    }

    fn parse_has(&self) -> bool {
        true
    }

    // A forgiving list drops what it cannot parse, so a typo would read as "no match".
    fn allow_forgiving_selectors(&self) -> bool {
        false
    }

    fn parse_non_ts_pseudo_class(
        &self,
        name: &str,
    ) -> Result<NonTSPseudoClass, cssparser::ParseError<Self::Error>> {
        NonTSPseudoClass::plain(&name.to_ascii_lowercase()).ok_or_else(|| self.refuse(name))
    }

    fn parse_non_ts_functional_pseudo_class(
        &self,
        name: &str,
        parser: &mut cssparser::Parser<'_>,
        _after_part: bool,
    ) -> Result<NonTSPseudoClass, cssparser::ParseError<Self::Error>> {
        if name.eq_ignore_ascii_case("lang") {
            let ranges = parser.parse_comma_separated(|input| {
                Ok::<_, cssparser::ParseError<Self::Error>>(
                    input.expect_ident_or_string()?.as_ref().to_owned(),
                )
            })?;
            Ok(NonTSPseudoClass::Lang(ranges.into()))
        } else if name.eq_ignore_ascii_case("-scrape-contains") {
            parser.skip_whitespace();
            let start = parser.position().byte_index();
            let needle = parser.expect_string()?;
            if needle.is_empty() {
                self.refused.set(Some(start..parser.position().byte_index()));
                return Err(cssparser::ParseError::custom(SelectorError::EmptyContainsArgument));
            }
            Ok(NonTSPseudoClass::Contains(needle.as_ref().into()))
        } else {
            Err(self.refuse(name))
        }
    }

    fn parse_pseudo_element(
        &self,
        name: &str,
    ) -> Result<PseudoElement, cssparser::ParseError<Self::Error>> {
        Err(self.refuse(name))
    }

    fn parse_functional_pseudo_element(
        &self,
        name: &str,
        _arguments: &mut cssparser::Parser<'_>,
    ) -> Result<PseudoElement, cssparser::ParseError<Self::Error>> {
        Err(self.refuse(name))
    }
}

/// Matching recurses once per combinator, so their number bounds the stack it needs.
pub(super) const MAX_COMBINATORS: usize = 256;

/// Parses a CSS selector string into a compiled selector list.
///
/// # Errors
///
/// Returns [`QueryError::InvalidSelector`] if the selector syntax is invalid, or if the string has
/// more than 256 combinators in total, counted over all selectors of the list and those nested in
/// them.
pub fn parse_selector(selector: &str) -> QueryResult<SelectorList<ScrapeSelector>> {
    let ours = SelectorParser::new(selector);
    let mut input = cssparser::Parser::new(selector);

    let list = SelectorList::parse(&ours, &mut input, ParseRelative::No).map_err(|error| {
        let range = ours.refused.take().unwrap_or_else(|| locate(&ours));
        invalid(selector, reason(&error.kind).to_string(), range)
    })?;

    if list.slice().iter().map(combinators).sum::<usize>() > MAX_COMBINATORS {
        return Err(invalid(
            selector,
            format!("too many combinators, the limit is {MAX_COMBINATORS}"),
            0..selector.len(),
        ));
    }
    Ok(list)
}

/// The error for the bytes `range` of `selector`.
fn invalid(selector: &str, message: String, range: Range<usize>) -> QueryError {
    QueryError::InvalidSelector {
        message,
        span: Some(SourceSpan::new(position(selector, range.start), position(selector, range.end))),
    }
}

/// The number of combinators in `selector`, those of nested lists and of `:has()` included.
fn combinators(selector: &Selector<ScrapeSelector>) -> usize {
    selector
        .iter_raw_match_order()
        .map(|component| {
            usize::from(component.is_combinator())
                + nested_selectors(component).map(combinators).sum::<usize>()
        })
        .sum()
}

/// Finds the token that makes the selector invalid, for the errors the parser did not refuse
/// itself.
///
/// The list is parsed again item by item, which stops right after the offender; parsing the whole
/// list skips to the next comma. A block counts as one token.
fn locate(ours: &SelectorParser<'_>) -> Range<usize> {
    use SelectorParseErrorKind as Kind;

    let mut input = cssparser::Parser::new(ours.source);
    let failure = loop {
        match Selector::parse(ours, &mut input) {
            Ok(_) => {
                if !matches!(input.next(), Ok(Token::Comma)) {
                    break None;
                }
            }
            Err(error) => break Some(error.kind),
        }
    };
    let stop = input.position().byte_index();

    let mut scan = cssparser::Parser::new(ours.source);
    let mut last = (stop..stop, false);
    while scan.position().byte_index() < stop {
        last = next_token(&mut scan);
    }
    let (last, is_block) = last;
    if is_block {
        return last;
    }
    match failure {
        // What is missing was expected at the next token.
        Some(ParseErrorKind::Custom(SelectorError::Syntax(
            Kind::EmptySelector | Kind::DanglingCombinator,
        ))) => {
            scan.skip_whitespace();
            next_token(&mut scan).0
        }
        Some(ParseErrorKind::Basic(BasicParseErrorKind::EndOfInput)) => stop..stop,
        _ => last,
    }
}

/// Reads one token, or a whole block, and returns its bytes and whether it is a block.
fn next_token(input: &mut cssparser::Parser<'_>) -> (Range<usize>, bool) {
    let start = input.position().byte_index();
    let is_block = matches!(
        input.next_including_whitespace_and_comments(),
        Ok(Token::Function(_)
            | Token::SquareBracketBlock
            | Token::ParenthesisBlock
            | Token::CurlyBracketBlock)
    );
    if is_block {
        // The content is of no interest and reading it cannot fail.
        let _: Result<(), cssparser::ParseError<()>> = input.parse_nested_block(|block| {
            while block.next().is_ok() {}
            Ok(())
        });
    }
    (start..input.position().byte_index(), is_block)
}

/// The position of the byte `offset`, with lines and columns counted as CSS counts them: CR, LF,
/// CR LF and form feed end a line, and columns are in UTF-16 units from 1.
fn position(selector: &str, offset: usize) -> SourcePosition {
    let mut line = 1;
    let mut column = 1;
    let mut chars = selector.get(..offset).unwrap_or(selector).chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '\n' | '\x0c') || c == '\r' && chars.peek() != Some(&'\n') {
            line += 1;
            column = 1;
        } else {
            column += c.len_utf16();
        }
    }
    SourcePosition::new(line, column, offset)
}

/// Words a parser error ourselves, so that no internal parser state reaches public messages.
fn reason(kind: &ParseErrorKind<SelectorError>) -> &'static str {
    use SelectorParseErrorKind as Kind;

    let custom = match kind {
        ParseErrorKind::Basic(basic) => {
            return match basic {
                BasicParseErrorKind::UnexpectedToken => "unexpected token",
                BasicParseErrorKind::EndOfInput => "unexpected end of input",
                BasicParseErrorKind::AtRuleInvalid
                | BasicParseErrorKind::AtRuleBodyInvalid
                | BasicParseErrorKind::QualifiedRuleInvalid => "invalid rule",
                BasicParseErrorKind::TooManyNestedBlocks => "too many nested blocks",
            };
        }
        ParseErrorKind::Custom(SelectorError::EmptyContainsArgument) => {
            return "the argument of :-scrape-contains() must not be empty";
        }
        ParseErrorKind::Custom(SelectorError::Syntax(custom)) => custom,
    };

    match custom {
        Kind::EmptySelector => "empty selector",
        Kind::DanglingCombinator => "combinator without a selector after it",
        Kind::NonCompoundSelector => "a compound selector is required here",
        Kind::NoQualifiedNameInAttributeSelector | Kind::InvalidQualNameInAttr => {
            "invalid attribute name"
        }
        Kind::UnexpectedTokenInAttributeSelector | Kind::ExpectedBarInAttr => {
            "unexpected token in an attribute selector"
        }
        Kind::BadValueInAttr => "invalid attribute value",
        Kind::ClassNeedsIdent => "a class name is expected after '.'",
        Kind::NoIdentForPseudo | Kind::PseudoElementExpectedIdent => "a name is expected after ':'",
        Kind::UnsupportedPseudoClassOrElement | Kind::InvalidState => {
            "unsupported pseudo-class or pseudo-element"
        }
        Kind::NonPseudoElementAfterSlotted
        | Kind::InvalidPseudoElementAfterSlotted
        | Kind::InvalidPseudoElementInsideWhere
        | Kind::PseudoElementExpectedColon => "misplaced pseudo-element",
        Kind::ExpectedNamespace | Kind::ExplicitNamespaceUnexpectedToken => "invalid namespace",
        Kind::UnexpectedIdent => "unexpected identifier",
    }
}

#[cfg(test)]
thread_local! {
    /// Steps to a sibling element on this thread: the work that counting positions costs.
    pub(super) static SIBLING_STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Adapter wrapping a DOM node for selector matching.
///
/// This type implements the [`selectors::Element`] trait, allowing our
/// arena-based DOM to be matched against CSS selectors.
#[derive(Debug, Clone, Copy)]
pub struct ElementWrapper<'a> {
    doc: &'a Document,
    id: NodeId,
}

impl<'a> ElementWrapper<'a> {
    /// Creates a new element wrapper.
    #[must_use]
    pub fn new(doc: &'a Document, id: NodeId) -> Self {
        Self { doc, id }
    }

    /// The node this wraps.
    pub(super) const fn id(&self) -> NodeId {
        self.id
    }

    /// The tag name as written in the document.
    pub(super) fn tag_name(self) -> Option<&'a str> {
        self.doc.get(self.id)?.kind.tag_name()
    }
}

impl PartialEq for ElementWrapper<'_> {
    fn eq(&self, other: &Self) -> bool {
        // Document equality via pointer comparison ensures elements from different documents
        // are never considered equal, maintaining correctness for cross-document operations.
        // NodeId equality alone is insufficient since different documents may have nodes
        // with the same ID but different content.
        std::ptr::eq(self.doc, other.doc) && self.id == other.id
    }
}

impl Eq for ElementWrapper<'_> {}

impl Element for ElementWrapper<'_> {
    type Impl = ScrapeSelector;

    fn opaque(&self) -> OpaqueElement {
        // The nth-index cache and `:scope` compare this address, so it has to be the node in the
        // arena: the wrapper is a temporary.
        self.doc.get(self.id).map_or_else(|| OpaqueElement::new(self.doc), OpaqueElement::new)
    }

    fn parent_element(&self) -> Option<Self> {
        let parent_id = self.doc.parent(self.id)?;
        let parent_node = self.doc.get(parent_id)?;
        if parent_node.kind.is_element() { Some(Self::new(self.doc, parent_id)) } else { None }
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        #[cfg(test)]
        SIBLING_STEPS.set(SIBLING_STEPS.get() + 1);

        let mut current = self.doc.prev_sibling(self.id);
        while let Some(sibling_id) = current {
            if let Some(node) = self.doc.get(sibling_id)
                && node.kind.is_element()
            {
                return Some(Self::new(self.doc, sibling_id));
            }
            current = self.doc.prev_sibling(sibling_id);
        }
        None
    }

    fn next_sibling_element(&self) -> Option<Self> {
        #[cfg(test)]
        SIBLING_STEPS.set(SIBLING_STEPS.get() + 1);

        let mut current = self.doc.next_sibling(self.id);
        while let Some(sibling_id) = current {
            if let Some(node) = self.doc.get(sibling_id)
                && node.kind.is_element()
            {
                return Some(Self::new(self.doc, sibling_id));
            }
            current = self.doc.next_sibling(sibling_id);
        }
        None
    }

    fn first_element_child(&self) -> Option<Self> {
        for child_id in self.doc.children(self.id) {
            if let Some(node) = self.doc.get(child_id)
                && node.kind.is_element()
            {
                return Some(Self::new(self.doc, child_id));
            }
        }
        None
    }

    fn is_html_element_in_html_document(&self) -> bool {
        true
    }

    fn has_local_name(&self, local_name: &<Self::Impl as SelectorImpl>::BorrowedLocalName) -> bool {
        self.doc
            .get(self.id)
            .and_then(|n| n.kind.tag_name())
            .is_some_and(|name| name.eq_ignore_ascii_case(local_name.as_str()))
    }

    fn has_namespace(&self, _ns: &<Self::Impl as SelectorImpl>::BorrowedNamespaceUrl) -> bool {
        // We don't track namespaces, so match everything
        true
    }

    fn is_same_type(&self, other: &Self) -> bool {
        self.doc
            .get(self.id)
            .and_then(|n| n.kind.tag_name())
            .zip(other.doc.get(other.id).and_then(|n| n.kind.tag_name()))
            .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
    }

    fn attr_matches(
        &self,
        ns: &NamespaceConstraint<&<Self::Impl as SelectorImpl>::NamespaceUrl>,
        local_name: &<Self::Impl as SelectorImpl>::BorrowedLocalName,
        operation: &AttrSelectorOperation<&<Self::Impl as SelectorImpl>::AttrValue>,
    ) -> bool {
        // In HTML, we don't track namespaces, so we accept all namespace constraints
        // - NamespaceConstraint::Any: matches any namespace (e.g., [*|href])
        // - NamespaceConstraint::Specific: matches a specific namespace (we ignore since HTML has
        //   no namespaces)
        let _ = ns;

        let Some(node) = self.doc.get(self.id) else { return false };
        let Some(attrs) = node.kind.attributes() else { return false };

        // HTML attribute names are case-insensitive
        let attr_name = local_name.as_str();
        let value = attrs.iter().find(|(k, _)| k.eq_ignore_ascii_case(attr_name)).map(|(_, v)| v);

        let Some(value) = value else { return false };

        operation.eval_str(value)
    }

    fn match_non_ts_pseudo_class(
        &self,
        pc: &NonTSPseudoClass,
        _context: &mut MatchingContext<Self::Impl>,
    ) -> bool {
        pc.matches(self.doc, self.id)
    }

    fn match_pseudo_element(
        &self,
        _pe: &PseudoElement,
        _context: &mut MatchingContext<Self::Impl>,
    ) -> bool {
        // No pseudo-elements supported
        false
    }

    fn is_link(&self) -> bool {
        is_link(self.doc, self.id)
    }

    fn is_html_slot_element(&self) -> bool {
        false
    }

    fn has_id(
        &self,
        id: &<Self::Impl as SelectorImpl>::Identifier,
        case_sensitivity: CaseSensitivity,
    ) -> bool {
        let Some(node) = self.doc.get(self.id) else { return false };
        let Some(attrs) = node.kind.attributes() else { return false };
        let Some(element_id) = attrs.get("id") else { return false };

        case_sensitivity.eq(element_id.as_bytes(), id.as_str().as_bytes())
    }

    fn has_class(
        &self,
        name: &<Self::Impl as SelectorImpl>::Identifier,
        case_sensitivity: CaseSensitivity,
    ) -> bool {
        let Some(node) = self.doc.get(self.id) else { return false };
        let Some(attrs) = node.kind.attributes() else { return false };
        let Some(class_attr) = attrs.get("class") else { return false };

        lists_class(class_attr, name.as_str(), case_sensitivity)
    }

    fn imported_part(
        &self,
        _name: &<Self::Impl as SelectorImpl>::Identifier,
    ) -> Option<<Self::Impl as SelectorImpl>::Identifier> {
        None
    }

    fn is_part(&self, _name: &<Self::Impl as SelectorImpl>::Identifier) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        // Element is empty if it has no element or text children
        for child_id in self.doc.children(self.id) {
            if let Some(node) = self.doc.get(child_id) {
                match &node.kind {
                    NodeKind::Element { .. } => return false,
                    NodeKind::Text { content } => {
                        if !crate::parser::is_html_whitespace(content) {
                            return false;
                        }
                    }
                    NodeKind::Comment { .. } => {}
                }
            }
        }
        true
    }

    fn is_root(&self) -> bool {
        match self.doc.get(self.id).map(|node| &node.kind) {
            Some(NodeKind::Element { namespace: Namespace::Xml, .. }) => {
                self.doc.root() == Some(self.id)
            }
            // The root of a fragment is not an `html` element and does not count.
            Some(NodeKind::Element { name, .. }) => {
                name == "html" && self.parent_element().is_none()
            }
            _ => false,
        }
    }

    fn apply_selector_flags(&self, _flags: ElementSelectorFlags) {
        // No-op: we don't need to track selector flags
    }

    fn add_element_unique_hashes(&self, _filter: &mut selectors::bloom::BloomFilter) -> bool {
        false
    }

    fn has_custom_state(&self, _name: &<Self::Impl as SelectorImpl>::Identifier) -> bool {
        false
    }
}

/// Checks if an element on its own matches a selector list, with `:scope` bound to it.
///
/// For many elements use a [`Matcher`], which keeps what it has found out.
#[must_use]
pub fn matches_selector(
    doc: &Document,
    id: NodeId,
    selectors: &SelectorList<ScrapeSelector>,
) -> bool {
    // A matcher allocates, which a selector that one walk answers has no use for.
    if selectors.slice().iter().any(needs_matcher_for_one) {
        let element = ElementWrapper::new(doc, id);
        selectors.slice().iter().any(|selector| !names_another_type(selector, element))
            && Matcher::new(doc, selectors, Some(id)).matches(id)
    } else {
        matches_selector_with_caches(doc, id, selectors, Some(id), &mut SelectorCaches::default())
    }
}

/// Matches one element on its own: nothing that it finds out about combinators is kept for the
/// next one.
///
/// `scope` is the element `:scope` stands for; without one it stands for the root element.
pub(super) fn matches_selector_with_caches(
    doc: &Document,
    id: NodeId,
    selectors: &SelectorList<ScrapeSelector>,
    scope: Option<NodeId>,
    caches: &mut SelectorCaches,
) -> bool {
    let element = ElementWrapper::new(doc, id);
    let mut context = MatchingContext::new(
        MatchingMode::Normal,
        None,
        caches,
        QuirksMode::NoQuirks,
        NeedsSelectorFlags::No,
        MatchingForInvalidation::No,
    );
    context.scope_element = scope.map(|scope| ElementWrapper::new(doc, scope).opaque());

    selectors.slice().iter().any(|selector| {
        selectors::matching::matches_selector(selector, 0, None, element, &mut context)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{Html5everParser, Parser};

    fn parse_doc(html: &str) -> Document {
        Html5everParser.parse(html).unwrap()
    }

    fn find_element_by_tag(doc: &Document, tag: &str) -> Option<NodeId> {
        doc.nodes().find(|(_, n)| n.kind.tag_name() == Some(tag)).map(|(id, _)| id)
    }

    /// #342, #467: positions are counted once, so a list takes about one sibling step per
    /// element. Counting each element's position on its own takes about 500 here.
    #[test]
    fn test_nth_child_takes_linear_sibling_steps() {
        const SIBLINGS: usize = 1_000;
        let doc = parse_doc(&format!("<ul>{}</ul>", "<li>x</li>".repeat(SIBLINGS)));

        SIBLING_STEPS.set(0);
        let found = crate::query::find_all(&doc, "li:nth-child(odd)").unwrap();

        assert_eq!(found.len(), SIBLINGS / 2);
        let steps = SIBLING_STEPS.get();
        // The lower bound shows that the counter is still wired to the matching.
        assert!((SIBLINGS..=2 * SIBLINGS).contains(&steps), "{steps}");
    }

    #[test]
    fn test_parse_simple_selector() {
        let selectors = parse_selector("div").unwrap();
        assert_eq!(selectors.slice().len(), 1);
    }

    #[test]
    fn test_parse_class_selector() {
        let selectors = parse_selector(".foo").unwrap();
        assert_eq!(selectors.slice().len(), 1);
    }

    #[test]
    fn test_parse_id_selector() {
        let selectors = parse_selector("#bar").unwrap();
        assert_eq!(selectors.slice().len(), 1);
    }

    #[test]
    fn test_parse_compound_selector() {
        let selectors = parse_selector("div.foo#bar").unwrap();
        assert_eq!(selectors.slice().len(), 1);
    }

    #[test]
    fn test_parse_descendant_combinator() {
        let selectors = parse_selector("div span").unwrap();
        assert_eq!(selectors.slice().len(), 1);
    }

    #[test]
    fn test_parse_child_combinator() {
        let selectors = parse_selector("div > span").unwrap();
        assert_eq!(selectors.slice().len(), 1);
    }

    #[test]
    fn test_parse_adjacent_sibling() {
        let selectors = parse_selector("h1 + p").unwrap();
        assert_eq!(selectors.slice().len(), 1);
    }

    #[test]
    fn test_parse_general_sibling() {
        let selectors = parse_selector("h1 ~ p").unwrap();
        assert_eq!(selectors.slice().len(), 1);
    }

    #[test]
    fn test_parse_attribute_exists() {
        let selectors = parse_selector("[href]").unwrap();
        assert_eq!(selectors.slice().len(), 1);
    }

    #[test]
    fn test_parse_attribute_equals() {
        let selectors = parse_selector("[type=\"text\"]").unwrap();
        assert_eq!(selectors.slice().len(), 1);
    }

    #[test]
    fn test_parse_multiple_selectors() {
        let selectors = parse_selector("div, span, p").unwrap();
        assert_eq!(selectors.slice().len(), 3);
    }

    #[test]
    fn test_parse_invalid_selector() {
        let result = parse_selector("[");
        assert!(result.is_err());
    }

    #[test]
    fn test_match_tag_selector() {
        let doc = parse_doc("<div><span>text</span></div>");
        let span_id = find_element_by_tag(&doc, "span").unwrap();
        let selectors = parse_selector("span").unwrap();
        assert!(matches_selector(&doc, span_id, &selectors));
    }

    #[test]
    fn test_match_class_selector() {
        let doc = parse_doc("<div class=\"foo bar\">text</div>");
        let div_id = find_element_by_tag(&doc, "div").unwrap();

        let selectors = parse_selector(".foo").unwrap();
        assert!(matches_selector(&doc, div_id, &selectors));

        let selectors = parse_selector(".bar").unwrap();
        assert!(matches_selector(&doc, div_id, &selectors));

        let selectors = parse_selector(".baz").unwrap();
        assert!(!matches_selector(&doc, div_id, &selectors));
    }

    #[test]
    fn test_match_id_selector() {
        let doc = parse_doc("<div id=\"main\">text</div>");
        let div_id = find_element_by_tag(&doc, "div").unwrap();

        let selectors = parse_selector("#main").unwrap();
        assert!(matches_selector(&doc, div_id, &selectors));

        let selectors = parse_selector("#other").unwrap();
        assert!(!matches_selector(&doc, div_id, &selectors));
    }

    #[test]
    fn test_match_compound_selector() {
        let doc = parse_doc("<div class=\"foo\" id=\"bar\">text</div>");
        let div_id = find_element_by_tag(&doc, "div").unwrap();

        let selectors = parse_selector("div.foo#bar").unwrap();
        assert!(matches_selector(&doc, div_id, &selectors));

        let selectors = parse_selector("div.foo#baz").unwrap();
        assert!(!matches_selector(&doc, div_id, &selectors));
    }

    #[test]
    fn test_match_attribute_exists() {
        let doc = parse_doc("<a href=\"/page\">link</a>");
        let a_id = find_element_by_tag(&doc, "a").unwrap();

        // Verify we have the right element
        let node = doc.get(a_id).unwrap();
        let attrs = node.kind.attributes().unwrap();
        assert!(attrs.contains_key("href"), "Element should have href attribute: {attrs:?}");

        let selectors = parse_selector("[href]").unwrap();
        assert_eq!(selectors.slice().len(), 1, "Should have one selector");
        assert!(matches_selector(&doc, a_id, &selectors), "Element with href should match [href]");

        let selectors = parse_selector("[title]").unwrap();
        assert!(!matches_selector(&doc, a_id, &selectors));
    }

    #[test]
    fn test_match_attribute_equals() {
        let doc = parse_doc("<input type=\"text\">");
        let input_id = find_element_by_tag(&doc, "input").unwrap();

        let selectors = parse_selector("[type=\"text\"]").unwrap();
        assert!(matches_selector(&doc, input_id, &selectors));

        let selectors = parse_selector("[type=\"password\"]").unwrap();
        assert!(!matches_selector(&doc, input_id, &selectors));
    }

    #[test]
    fn test_element_is_empty() {
        let doc = parse_doc("<div></div><span>text</span>");
        let div_id = find_element_by_tag(&doc, "div").unwrap();
        let span_id = find_element_by_tag(&doc, "span").unwrap();

        let selectors = parse_selector(":empty").unwrap();
        assert!(matches_selector(&doc, div_id, &selectors));
        assert!(!matches_selector(&doc, span_id, &selectors));
    }

    #[test]
    fn test_element_first_child() {
        let doc = parse_doc("<ul><li>first</li><li>second</li></ul>");

        // Find first li
        let first_li =
            doc.nodes().find(|(_, n)| n.kind.tag_name() == Some("li")).map(|(id, _)| id).unwrap();

        let selectors = parse_selector("li:first-child").unwrap();
        assert!(matches_selector(&doc, first_li, &selectors));
    }

    #[test]
    fn test_match_not_selector() {
        let doc = parse_doc("<div class=\"foo\">a</div><div class=\"bar\">b</div>");

        let divs: Vec<_> = doc
            .nodes()
            .filter(|(_, n)| n.kind.tag_name() == Some("div"))
            .map(|(id, _)| id)
            .collect();

        let selectors = parse_selector("div:not(.foo)").unwrap();

        // Only the second div (with class="bar") should match
        let match_count = divs.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(match_count, 1);
    }

    // ==================== Attribute Substring Selectors ====================

    #[test]
    fn test_match_attribute_prefix() {
        let doc = parse_doc(
            r#"<a href="https://example.com">secure</a><a href="http://example.com">insecure</a>"#,
        );

        let links: Vec<_> =
            doc.nodes().filter(|(_, n)| n.kind.tag_name() == Some("a")).map(|(id, _)| id).collect();
        assert_eq!(links.len(), 2);

        let selectors = parse_selector("[href^=\"https\"]").unwrap();
        let match_count =
            links.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(match_count, 1, "[attr^=prefix] should match elements starting with prefix");
    }

    #[test]
    fn test_match_attribute_suffix() {
        let doc = parse_doc(r#"<a href="/page.html">html</a><a href="/page.pdf">pdf</a>"#);

        let links: Vec<_> =
            doc.nodes().filter(|(_, n)| n.kind.tag_name() == Some("a")).map(|(id, _)| id).collect();
        assert_eq!(links.len(), 2);

        let selectors = parse_selector("[href$=\".html\"]").unwrap();
        let match_count =
            links.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(match_count, 1, "[attr$=suffix] should match elements ending with suffix");
    }

    #[test]
    fn test_match_attribute_contains() {
        let doc = parse_doc(r#"<a href="/foo/bar/baz">yes</a><a href="/qux">no</a>"#);

        let links: Vec<_> =
            doc.nodes().filter(|(_, n)| n.kind.tag_name() == Some("a")).map(|(id, _)| id).collect();
        assert_eq!(links.len(), 2);

        let selectors = parse_selector("[href*=\"bar\"]").unwrap();
        let match_count =
            links.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(match_count, 1, "[attr*=substring] should match elements containing substring");
    }

    #[test]
    fn test_match_attribute_word() {
        let doc = parse_doc(r#"<div class="foo bar baz">yes</div><div class="foobar">no</div>"#);

        let divs: Vec<_> = doc
            .nodes()
            .filter(|(_, n)| n.kind.tag_name() == Some("div"))
            .map(|(id, _)| id)
            .collect();
        assert_eq!(divs.len(), 2);

        let selectors = parse_selector("[class~=\"bar\"]").unwrap();
        let match_count = divs.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(
            match_count, 1,
            "[attr~=word] should match elements with word in space-separated list"
        );
    }

    #[test]
    fn test_match_attribute_lang() {
        let doc = parse_doc(
            r#"<div lang="en-US">US</div><div lang="en-GB">GB</div><div lang="fr">FR</div>"#,
        );

        let divs: Vec<_> = doc
            .nodes()
            .filter(|(_, n)| n.kind.tag_name() == Some("div"))
            .map(|(id, _)| id)
            .collect();
        assert_eq!(divs.len(), 3);

        let selectors = parse_selector("[lang|=\"en\"]").unwrap();
        let match_count = divs.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(match_count, 2, "[attr|=lang] should match 'en' and 'en-*' values");
    }

    // ==================== Pseudo-class Selectors ====================

    #[test]
    fn test_match_nth_child_even() {
        let doc = parse_doc("<ul><li>1</li><li>2</li><li>3</li><li>4</li></ul>");

        let lis: Vec<_> = doc
            .nodes()
            .filter(|(_, n)| n.kind.tag_name() == Some("li"))
            .map(|(id, _)| id)
            .collect();
        assert_eq!(lis.len(), 4);

        let selectors = parse_selector("li:nth-child(even)").unwrap();
        let match_count = lis.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(match_count, 2, ":nth-child(even) should match 2nd and 4th elements");
    }

    #[test]
    fn test_match_nth_child_2n_plus_1() {
        let doc = parse_doc("<ul><li>1</li><li>2</li><li>3</li><li>4</li></ul>");

        let lis: Vec<_> = doc
            .nodes()
            .filter(|(_, n)| n.kind.tag_name() == Some("li"))
            .map(|(id, _)| id)
            .collect();
        assert_eq!(lis.len(), 4);

        let selectors = parse_selector("li:nth-child(2n+1)").unwrap();
        let match_count = lis.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(match_count, 2, ":nth-child(2n+1) should match odd elements (1st and 3rd)");
    }

    #[test]
    fn test_match_last_child() {
        let doc = parse_doc("<ul><li id=\"first\">1</li><li id=\"last\">2</li></ul>");

        let lis: Vec<_> = doc
            .nodes()
            .filter(|(_, n)| n.kind.tag_name() == Some("li"))
            .map(|(id, _)| id)
            .collect();
        assert_eq!(lis.len(), 2);

        let selectors = parse_selector("li:last-child").unwrap();
        let matches: Vec<_> =
            lis.iter().filter(|id| matches_selector(&doc, **id, &selectors)).collect();
        assert_eq!(matches.len(), 1, ":last-child should match exactly one element");

        // Verify it's the last one
        let last_id = matches[0];
        let node = doc.get(*last_id).unwrap();
        let attrs = node.kind.attributes().unwrap();
        assert_eq!(attrs.get("id"), Some("last"));
    }

    // ==================== Sibling Combinator Selectors ====================

    #[test]
    fn test_match_adjacent_sibling() {
        let doc = parse_doc("<h1>Title</h1><p>First paragraph</p><p>Second paragraph</p>");

        let ps: Vec<_> =
            doc.nodes().filter(|(_, n)| n.kind.tag_name() == Some("p")).map(|(id, _)| id).collect();
        assert_eq!(ps.len(), 2);

        let selectors = parse_selector("h1 + p").unwrap();
        let match_count = ps.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(match_count, 1, "h1 + p should match only the immediately adjacent paragraph");
    }

    #[test]
    fn test_match_general_sibling() {
        let doc = parse_doc("<h1>Title</h1><p>First</p><p>Second</p>");

        let ps: Vec<_> =
            doc.nodes().filter(|(_, n)| n.kind.tag_name() == Some("p")).map(|(id, _)| id).collect();
        assert_eq!(ps.len(), 2);

        let selectors = parse_selector("h1 ~ p").unwrap();
        let match_count = ps.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(match_count, 2, "h1 ~ p should match all following sibling paragraphs");
    }

    #[test]
    fn test_match_general_sibling_not_preceding() {
        let doc = parse_doc("<p>Before</p><h1>Title</h1><p>After</p>");

        let ps: Vec<_> =
            doc.nodes().filter(|(_, n)| n.kind.tag_name() == Some("p")).map(|(id, _)| id).collect();
        assert_eq!(ps.len(), 2);

        let selectors = parse_selector("h1 ~ p").unwrap();
        let match_count = ps.iter().filter(|id| matches_selector(&doc, **id, &selectors)).count();
        assert_eq!(match_count, 1, "h1 ~ p should not match paragraphs preceding h1");
    }

    #[test]
    fn test_match_adjacent_sibling_requires_immediate() {
        let doc = parse_doc("<h1>Title</h1><div>Separator</div><p>Paragraph</p>");

        let p_id = find_element_by_tag(&doc, "p").unwrap();

        let selectors = parse_selector("h1 + p").unwrap();
        assert!(
            !matches_selector(&doc, p_id, &selectors),
            "h1 + p should not match when div is between them"
        );
    }

    // ==================== matches_selector_with_caches ====================

    #[test]
    fn test_matches_selector_with_caches() {
        let doc = parse_doc("<ul><li>A</li><li>B</li><li>C</li></ul>");
        let selectors = parse_selector("li").unwrap();

        let mut caches = SelectorCaches::default();
        let count = doc
            .nodes()
            .filter(|(id, n)| {
                n.kind.is_element()
                    && matches_selector_with_caches(&doc, *id, &selectors, None, &mut caches)
            })
            .count();
        assert_eq!(count, 3);
    }

    #[test]
    fn test_parse_error_span_covers_the_offending_token() {
        for (selector, token) in [
            ("li, \u{1d4b3}[", "["),
            ("\u{e9}:hover, p", "hover"),
            ("p::\u{e9}(1), q", "\u{e9}"),
            ("a:h\\6fver", "h\\6fver"),
            ("li:first-child a:hover", "hover"),
            ("p:not(.a, ..b) q", "not(.a, ..b)"),
            ("p:nth-child(2x) a", "nth-child(2x)"),
            ("a >\r\n", ""),
        ] {
            let error = parse_selector(selector).unwrap_err();
            let span = error.span().unwrap();

            assert_eq!(&selector[span.start.offset..span.end.offset], token, "{selector}");
        }
    }

    #[test]
    fn test_parse_error_position_counts_css_lines_and_utf16_columns() {
        let error = parse_selector("a,\r\n\u{1d4b3}:hover").unwrap_err();
        let span = error.span().unwrap();

        assert_eq!((span.start.line, span.start.column), (2, 4));
    }
}
