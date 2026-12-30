//! Matches selectors against many elements in time proportional to the size of the document.
//!
//! A [`Matcher`] remembers per compound selector and element what it has found out about
//! combinators, counts the positions among siblings once per group of siblings, and walks in
//! loops. It takes over `:has()` and `of S` as well. Compound selectors that need none of this are
//! matched by the `selectors` crate.

use std::{borrow::Cow, collections::HashMap, iter::successors};

use cssparser::ToCss;
use selectors::{
    Element, OpaqueElement,
    attr::{
        AttrSelectorOperation, AttrSelectorOperator, CaseSensitivity, NamespaceConstraint,
        ParsedAttrSelectorOperation, ParsedCaseSensitivity,
    },
    context::{
        MatchingContext, MatchingForInvalidation, MatchingMode, NeedsSelectorFlags, QuirksMode,
        SelectorCaches,
    },
    matching::{
        SubjectOrPseudoElement, matches_compound_selector, to_unconditional_case_sensitivity,
    },
    parser::{Combinator, Component, NthSelectorData, Selector, SelectorList},
};

use super::{
    pseudo::NonTSPseudoClass,
    selector::{CssLocalName, CssString, ElementWrapper, ScrapeSelector, parse_selector},
};
use crate::dom::{Document, NodeId};

type Context<'c> = MatchingContext<'c, ScrapeSelector>;

/// Matches one selector list against elements of one document, with one element as `:scope`.
///
/// The remembered answers hold for one document and one scope only, so both are fixed here.
/// However many elements are matched, each compound selector is tried at most once per element,
/// and the answers about combinators take at most two bits per node for each of them, those
/// inside `:has()` included. For positions among siblings, as `:nth-of-type()` asks for, each
/// group of siblings is walked once for each way of counting, however many compound selectors of
/// the list use it; each written `of S` is a way of its own, which keeps one position per sibling
/// and counts no further than the element asked about.
///
/// `:-scrape-contains()` is outside these bounds: it reads the text under every element it is
/// tried on.
pub struct Matcher<'a> {
    doc: &'a Document,
    scope: Option<OpaqueElement>,
    members: Vec<Complex<'a>>,
    counts: Counts,
    caches: SelectorCaches,
}

impl<'a> Matcher<'a> {
    /// Prepares `selectors` for matching in `doc`; `:scope` stands for `scope`, or without one
    /// for the root element.
    pub fn new(
        doc: &'a Document,
        selectors: &'a SelectorList<ScrapeSelector>,
        scope: Option<NodeId>,
    ) -> Self {
        let mut counts = Counts::new();
        let members =
            selectors.slice().iter().map(|selector| complex(selector, &mut counts)).collect();
        Self {
            doc,
            scope: scope.map(|scope| ElementWrapper::new(doc, scope).opaque()),
            members,
            counts,
            caches: SelectorCaches::default(),
        }
    }

    /// Whether the element `id` matches one of the selectors.
    pub fn matches(&mut self, id: NodeId) -> bool {
        let mut context = MatchingContext::new(
            MatchingMode::Normal,
            None,
            &mut self.caches,
            QuirksMode::NoQuirks,
            NeedsSelectorFlags::No,
            MatchingForInvalidation::No,
        );
        context.scope_element = self.scope;
        let element = ElementWrapper::new(self.doc, id);
        let mut walk = Walk { context, counts: &mut self.counts };
        self.members.iter_mut().any(|compounds| matches_from(compounds, element, &mut walk))
    }
}

/// The ways of counting siblings that a selector list asks for, each with the nodes it has
/// counted.
type Counts = Vec<(Count, Answers)>;

/// What one call of [`Matcher::matches`] hands down the recursion.
struct Walk<'c> {
    context: Context<'c>,
    counts: &'c mut Counts,
}

/// The compound selectors of a complex selector: from right to left, those of a relative selector
/// in `:has()` from left to right. Either way the walk starts at the first one.
type Complex<'s> = Vec<Compound<'s>>;

struct Compound<'s> {
    selector: &'s Selector<ScrapeSelector>,
    /// Where the compound starts among the components of `selector`, in match order.
    offset: usize,
    /// The combinator that leads to the compound on the left.
    combinator: Option<Combinator>,
    /// The components one by one, when the `selectors` crate cannot take them all.
    parts: Option<Vec<Part<'s>>>,
    /// The type selector: elements of another name need no counting.
    name: Option<&'s CssLocalName>,
    /// Where in [`Counts`] the ways of counting are that the components ask for.
    counts: Vec<usize>,
    /// About the compounds on the left, by the node the combinator leads to: whether they match
    /// it, or for a descendant or `~` combinator, it or a node further along.
    ///
    /// In `:has()`, about this compound and those after it, by the node the combinator starts
    /// from: whether they are found at a descendant of it, or at a later sibling.
    found: Answers,
}

fn complex<'s>(selector: &'s Selector<ScrapeSelector>, counts: &mut Counts) -> Complex<'s> {
    selector
        .iter_raw_match_order()
        .as_slice()
        .split_inclusive(Component::is_combinator)
        .scan(0, |next, components| {
            let offset = *next;
            *next += components.len();
            Some(Compound::new(selector, offset, components, counts))
        })
        .collect()
}

impl<'s> Compound<'s> {
    fn new(
        selector: &'s Selector<ScrapeSelector>,
        offset: usize,
        components: &'s [Component<ScrapeSelector>],
        table: &mut Counts,
    ) -> Self {
        let (components, combinator) = match components.split_last() {
            Some((&Component::Combinator(combinator), rest)) => (rest, Some(combinator)),
            _ => (components, None),
        };
        let parts = components
            .iter()
            .any(needs_parts)
            .then(|| components.iter().map(|component| Part::new(component, table)).collect())
            .flatten();
        let name = components.iter().find_map(|component| match component {
            Component::LocalName(name) => Some(&name.lower_name),
            _ => None,
        });
        let mut counts = Vec::new();
        collect_counts(components, table, &mut counts);
        counts.sort_unstable();
        counts.dedup();
        Self { selector, offset, combinator, parts, name, counts, found: Answers::default() }
    }

    /// Whether `element` matches the components of the compound, combinators aside.
    ///
    /// Every query runs this for every element it looks at, so the call is worth saving.
    #[expect(clippy::inline_always, reason = "left to the compiler, plain scans are 10% slower")]
    #[inline(always)]
    fn matches(&mut self, element: ElementWrapper<'_>, walk: &mut Walk<'_>) -> bool {
        #[cfg(test)]
        tests::count_step();

        // Most compounds count nothing, and need no look at the name of the element.
        if !self.counts.is_empty() {
            self.count(element, walk);
        }
        match &mut self.parts {
            None => matches_compound_selector(
                &mut self.selector.iter_from(self.offset),
                element,
                &mut walk.context,
                SubjectOrPseudoElement::No,
            )
            .to_bool(false),
            Some(parts) => parts.iter_mut().all(|part| part.matches(element, walk)),
        }
    }

    /// Counts the siblings of `element` in the ways that have not reached it yet.
    fn count(&self, element: ElementWrapper<'_>, walk: &mut Walk<'_>) {
        if self.name.is_some_and(|name| !element.has_local_name(name)) {
            return;
        }
        for &index in &self.counts {
            let (count, counted) = &mut walk.counts[index];
            if counted.get(element.id()).is_none() {
                count.siblings(element, counted, &mut walk.context);
            }
        }
    }
}

/// A way of numbering siblings; matching keeps the positions for each apart.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Count {
    of_type: bool,
    from_end: bool,
}

impl Count {
    /// Adds the ways that `data` needs; `:first-child` and `:last-child` need none.
    fn add(data: &NthSelectorData, table: &mut Counts, counts: &mut Vec<usize>) {
        let of_type = data.ty.is_of_type();
        if data.is_simple_edge() || data.ty.is_only() && !of_type {
            return;
        }
        let ends: &[bool] =
            if data.ty.is_only() { &[false, true] } else { &[data.ty.is_from_end()] };
        for &from_end in ends {
            let count = Self { of_type, from_end };
            let known = table.iter().position(|(other, _)| count == *other);
            counts.push(known.unwrap_or_else(|| {
                table.push((count, Answers::default()));
                table.len() - 1
            }));
        }
    }

    /// Walks the siblings of `element` once and stores the position of each in the matching
    /// context, so that no position has to be counted on its own.
    fn siblings(
        self,
        element: ElementWrapper<'_>,
        counted: &mut Answers,
        context: &mut Context<'_>,
    ) {
        let (back, on): (Step<'_>, Step<'_>) = steps_from(self.from_end);
        let edge = successors(Some(element), back).last();

        let mut all = 0;
        let mut by_name = HashMap::new();
        for sibling in successors(edge, on) {
            counted.set(sibling.id(), true);
            let position = if self.of_type {
                by_name.entry(sibling.lowercase_name()).or_insert(0)
            } else {
                &mut all
            };
            *position += 1;
            context
                .nth_index_cache(self.of_type, self.from_end, &[])
                .insert(sibling.opaque(), *position);
        }
    }
}

type Step<'d> = fn(&ElementWrapper<'d>) -> Option<ElementWrapper<'d>>;

/// The steps against and along the direction of counting: from the first sibling on, or
/// `from_end` from the last one.
fn steps_from<'d>(from_end: bool) -> (Step<'d>, Step<'d>) {
    if from_end {
        (Element::next_sibling_element, Element::prev_sibling_element)
    } else {
        (Element::prev_sibling_element, Element::next_sibling_element)
    }
}

impl<'d> ElementWrapper<'d> {
    /// The tag name as `:nth-of-type()` compares it, ignoring ASCII case.
    fn lowercase_name(self) -> Cow<'d, str> {
        let name = self.tag_name().unwrap_or_default();
        if name.bytes().any(|byte| byte.is_ascii_uppercase()) {
            Cow::Owned(name.to_ascii_lowercase())
        } else {
            Cow::Borrowed(name)
        }
    }
}

/// The counting that the `selectors` crate or a [`Part::Counting`] can ask for when `components`
/// are matched on one element. What is inside `:has()` or `of S` counts for itself.
fn collect_counts(
    components: &[Component<ScrapeSelector>],
    table: &mut Counts,
    counts: &mut Vec<usize>,
) {
    for component in components {
        match component {
            Component::Nth(data) => Count::add(data, table, counts),
            Component::Is(list) | Component::Where(list) | Component::Negation(list) => {
                for selector in list.slice() {
                    collect_counts(selector.iter_raw_match_order().as_slice(), table, counts);
                }
            }
            _ => {}
        }
    }
}

/// Whether `selector` needs a [`Matcher`]: it has a combinator, `:has()` or `of S`, in itself or
/// in a list.
fn needs_matcher(selector: &Selector<ScrapeSelector>) -> bool {
    selector
        .iter_raw_match_order()
        .any(|component| component.is_combinator() || needs_parts(component))
}

/// Whether matching a single element needs a [`Matcher`].
///
/// An `of S` that looks at nothing but each sibling itself takes the `selectors` crate one walk
/// along them, and saves it compiling the selector.
pub(super) fn needs_matcher_for_one(selector: &Selector<ScrapeSelector>) -> bool {
    selector.iter_raw_match_order().any(|component| match component {
        Component::NthOf(data) => !data.selectors().iter().all(looks_at_one_element),
        Component::Is(list) | Component::Where(list) | Component::Negation(list) => {
            list.slice().iter().any(needs_matcher_for_one)
        }
        other => other.is_combinator() || needs_parts(other),
    })
}

/// Whether `selector` has no combinator and nothing that walks to other elements to count them or
/// to look for them.
fn looks_at_one_element(selector: &Selector<ScrapeSelector>) -> bool {
    !needs_matcher(selector)
        && selector.iter_raw_match_order().all(|component| match component {
            Component::Nth(_) => false,
            Component::Is(list) | Component::Where(list) | Component::Negation(list) => {
                list.slice().iter().all(looks_at_one_element)
            }
            _ => true,
        })
}

/// Whether `selector` asks for a type that `element` does not have, which decides the match
/// without a [`Matcher`].
pub(super) fn names_another_type(
    selector: &Selector<ScrapeSelector>,
    element: ElementWrapper<'_>,
) -> bool {
    selector.iter().any(|component| {
        matches!(component, Component::LocalName(name) if !element.has_local_name(&name.lower_name))
    })
}

/// Whether a compound with `component` has to be matched component by component.
fn needs_parts(component: &Component<ScrapeSelector>) -> bool {
    match component {
        Component::Has(_) | Component::NthOf(_) => true,
        Component::Is(list) | Component::Where(list) | Component::Negation(list) => {
            list.slice().iter().any(needs_matcher)
        }
        _ => false,
    }
}

/// Whether `element` matches the first of `compounds` and the others hold to its left.
fn matches_from(
    compounds: &mut [Compound<'_>],
    element: ElementWrapper<'_>,
    walk: &mut Walk<'_>,
) -> bool {
    let Some((compound, left)) = compounds.split_first_mut() else { return false };
    if !compound.matches(element, walk) {
        return false;
    }

    let found = &mut compound.found;
    match compound.combinator {
        None => true,
        Some(Combinator::NextSibling) => {
            element.prev_sibling_element().is_some_and(|sibling| matches_from(left, sibling, walk))
        }
        Some(Combinator::Child) => element.parent_element().is_some_and(|parent| {
            found.get(parent.id()).unwrap_or_else(|| {
                let answer = matches_from(left, parent, walk);
                found.set(parent.id(), answer);
                answer
            })
        }),
        Some(Combinator::Descendant) => element
            .parent_element()
            .is_some_and(|first| search(found, left, first, Element::parent_element, walk)),
        Some(Combinator::LaterSibling) => element
            .prev_sibling_element()
            .is_some_and(|first| search(found, left, first, Element::prev_sibling_element, walk)),
        // Lead to pseudo-elements and shadow trees, which this DOM does not have.
        Some(Combinator::PseudoElement | Combinator::SlotAssignment | Combinator::Part) => false,
    }
}

/// Whether `compounds` match `first` or an element that `next` leads to from there, remembered
/// for every element passed on the way.
fn search<'d>(
    found: &mut Answers,
    compounds: &mut [Compound<'_>],
    first: ElementWrapper<'d>,
    next: Step<'d>,
    walk: &mut Walk<'_>,
) -> bool {
    let mut at = Some(first);
    let mut answer = false;
    while let Some(element) = at {
        #[cfg(test)]
        tests::count_step();
        if let Some(known) = found.get(element.id()) {
            answer = known;
            break;
        }
        if matches_from(compounds, element, walk) {
            found.set(element.id(), true);
            answer = true;
            break;
        }
        at = next(&element);
    }

    let mut passed = Some(first);
    while let Some(element) = passed
        && passed != at
    {
        found.set(element.id(), answer);
        passed = next(&element);
    }
    answer
}

/// Whether the `compounds` of a relative selector are found from `from`, led there by the
/// combinator of the first one.
///
/// The answers do not depend on the element that `:has()` is asked of, so all of them share what
/// has been found out, and only as much of the tree is walked as the question takes.
fn leads_to(compounds: &mut [Compound<'_>], from: ElementWrapper<'_>, walk: &mut Walk<'_>) -> bool {
    let Some((compound, rest)) = compounds.split_first_mut() else { return false };
    match compound.combinator {
        Some(Combinator::NextSibling) => {
            from.next_sibling_element().is_some_and(|next| holds_at(compound, rest, next, walk))
        }
        Some(Combinator::LaterSibling) => at_later_sibling(compound, rest, from, walk),
        Some(Combinator::Child) => from.first_element_child().is_some_and(|child| {
            holds_at(compound, rest, child, walk) || at_later_sibling(compound, rest, child, walk)
        }),
        Some(Combinator::Descendant) => at_descendant(compound, rest, from, walk),
        None | Some(Combinator::PseudoElement | Combinator::SlotAssignment | Combinator::Part) => {
            false
        }
    }
}

/// Whether `compound` matches `element` and the compounds of `rest` are found from there.
fn holds_at(
    compound: &mut Compound<'_>,
    rest: &mut [Compound<'_>],
    element: ElementWrapper<'_>,
    walk: &mut Walk<'_>,
) -> bool {
    compound.matches(element, walk) && (rest.is_empty() || leads_to(rest, element, walk))
}

/// Whether [`holds_at`] is true for a sibling after `from`, remembered for every sibling passed.
fn at_later_sibling(
    compound: &mut Compound<'_>,
    rest: &mut [Compound<'_>],
    from: ElementWrapper<'_>,
    walk: &mut Walk<'_>,
) -> bool {
    let mut at = from;
    let answer = loop {
        #[cfg(test)]
        tests::count_step();
        if let Some(known) = compound.found.get(at.id()) {
            break known;
        }
        let Some(next) = at.next_sibling_element() else { break false };
        if holds_at(compound, rest, next, walk) {
            break true;
        }
        at = next;
    };

    let mut passed = Some(from);
    while let Some(element) = passed {
        compound.found.set(element.id(), answer);
        passed = if element == at { None } else { element.next_sibling_element() };
    }
    answer
}

/// Whether [`holds_at`] is true for a descendant of `root`.
///
/// Walks the subtree in document order until the first hit. A node is answered "no" once its whole
/// subtree has been passed, and on a hit its ancestors up to `root` are answered "yes".
fn at_descendant(
    compound: &mut Compound<'_>,
    rest: &mut [Compound<'_>],
    root: ElementWrapper<'_>,
    walk: &mut Walk<'_>,
) -> bool {
    if let Some(known) = compound.found.get(root.id()) {
        return known;
    }
    let mut parent = root;
    let mut at = root.first_element_child();
    loop {
        while let Some(element) = at {
            #[cfg(test)]
            tests::count_step();
            let known = compound.found.get(element.id());
            if known == Some(true) || holds_at(compound, rest, element, walk) {
                for ancestor in successors(Some(parent), |&node| {
                    if node == root { None } else { node.parent_element() }
                }) {
                    compound.found.set(ancestor.id(), true);
                }
                return true;
            }
            at = if known.is_none() {
                parent = element;
                element.first_element_child()
            } else {
                element.next_sibling_element()
            };
        }
        compound.found.set(parent.id(), false);
        if parent == root {
            return false;
        }
        at = parent.next_sibling_element();
        let Some(up) = parent.parent_element() else { return false };
        parent = up;
    }
}

/// One component of a compound selector that is matched component by component.
enum Part<'s> {
    /// `:is()` or `:where()`, or `:not()` when `negated`.
    List {
        negated: bool,
        members: Vec<Complex<'s>>,
    },
    /// `:has()` with its relative selectors.
    Has(Vec<Complex<'s>>),
    NthOf(NthOf<'s>),
    /// A counting pseudo-class, as a selector of its own so that it can be matched alone.
    Counting(Selector<ScrapeSelector>),
    Simple(Simple<'s>),
}

impl<'s> Part<'s> {
    /// `None` for a component that is matched only as part of its whole compound.
    fn new(component: &'s Component<ScrapeSelector>, counts: &mut Counts) -> Option<Self> {
        Some(match component {
            Component::Is(list) | Component::Where(list) => {
                Self::List { negated: false, members: complexes(list.slice(), counts) }
            }
            Component::Negation(list) => {
                Self::List { negated: true, members: complexes(list.slice(), counts) }
            }
            Component::Has(list) => Self::Has(
                list.iter()
                    .map(|relative| {
                        let mut compounds = complex(&relative.selector, counts);
                        // The anchor is where the walk comes from.
                        compounds.pop();
                        compounds.reverse();
                        compounds
                    })
                    .collect(),
            ),
            Component::NthOf(data) => Self::NthOf(NthOf {
                data: *data.nth_data(),
                members: complexes(data.selectors(), counts),
                positions: HashMap::new(),
            }),
            Component::Nth(_) => Self::Counting(
                parse_selector(&component.to_css_string()).ok()?.slice().first()?.clone(),
            ),
            other => Self::Simple(Simple::new(other)?),
        })
    }

    fn matches(&mut self, element: ElementWrapper<'_>, walk: &mut Walk<'_>) -> bool {
        match self {
            Self::List { negated, members } => {
                members.iter_mut().any(|compounds| matches_from(compounds, element, walk))
                    != *negated
            }
            Self::Has(relatives) => {
                relatives.iter_mut().any(|compounds| leads_to(compounds, element, walk))
            }
            Self::NthOf(nth_of) => nth_of.matches(element, walk),
            Self::Counting(selector) => matches_compound_selector(
                &mut selector.iter(),
                element,
                &mut walk.context,
                SubjectOrPseudoElement::No,
            )
            .to_bool(false),
            Self::Simple(simple) => simple.matches(element, &mut walk.context),
        }
    }
}

fn complexes<'s>(
    selectors: &'s [Selector<ScrapeSelector>],
    counts: &mut Counts,
) -> Vec<Complex<'s>> {
    selectors.iter().map(|selector| complex(selector, counts)).collect()
}

/// `:nth-child(An+B of S)` or `:nth-last-child()` with `of S`.
struct NthOf<'s> {
    data: NthSelectorData,
    members: Vec<Complex<'s>>,
    /// For every sibling counted so far: how many match `S` up to and including it, and whether
    /// it does itself.
    positions: HashMap<NodeId, (i32, bool)>,
}

impl NthOf<'_> {
    fn matches(&mut self, element: ElementWrapper<'_>, walk: &mut Walk<'_>) -> bool {
        let counted = self.positions.get(&element.id()).copied();
        let (position, listed) = counted.unwrap_or_else(|| self.count(element, walk));
        listed && self.data.an_plus_b.matches_index(position)
    }

    /// Numbers the siblings from the last one counted, or from the edge, up to `element`.
    fn count(&mut self, element: ElementWrapper<'_>, walk: &mut Walk<'_>) -> (i32, bool) {
        let (back, on): (Step<'_>, Step<'_>) = steps_from(self.data.ty.is_from_end());
        let mut first = element;
        let mut position = 0;
        while let Some(previous) = back(&first) {
            if let Some(&(before, _)) = self.positions.get(&previous.id()) {
                position = before;
                break;
            }
            first = previous;
        }

        let mut at = first;
        loop {
            let listed = self.members.iter_mut().any(|compounds| matches_from(compounds, at, walk));
            position += i32::from(listed);
            self.positions.insert(at.id(), (position, listed));
            match on(&at) {
                Some(next) if at != element => at = next,
                _ => return (position, listed),
            }
        }
    }
}

/// A component that is matched alone, through the methods of [`Element`].
#[derive(Clone, Copy)]
enum Simple<'s> {
    Any,
    Name(&'s CssLocalName),
    Id(&'s CssString),
    Class(&'s CssString),
    Attribute(&'s CssLocalName, Option<ValueTest<'s>>),
    Root,
    Empty,
    Scope,
    State(&'s NonTSPseudoClass),
}

#[derive(Clone, Copy)]
struct ValueTest<'s> {
    operator: AttrSelectorOperator,
    case: ParsedCaseSensitivity,
    value: &'s CssString,
}

impl<'s> Simple<'s> {
    fn new(component: &'s Component<ScrapeSelector>) -> Option<Self> {
        Some(match component {
            Component::ExplicitUniversalType
            | Component::ExplicitAnyNamespace
            | Component::ExplicitNoNamespace => Self::Any,
            Component::LocalName(name) => Self::Name(&name.lower_name),
            Component::ID(id) => Self::Id(id),
            Component::Class(class) => Self::Class(class),
            Component::AttributeInNoNamespaceExists { local_name_lower, .. } => {
                Self::Attribute(local_name_lower, None)
            }
            Component::AttributeInNoNamespace { local_name, operator, value, case_sensitivity } => {
                Self::Attribute(
                    local_name,
                    Some(ValueTest { operator: *operator, case: *case_sensitivity, value }),
                )
            }
            Component::AttributeOther(attribute) => Self::Attribute(
                &attribute.local_name_lower,
                match &attribute.operation {
                    ParsedAttrSelectorOperation::Exists => None,
                    ParsedAttrSelectorOperation::WithValue {
                        operator,
                        case_sensitivity,
                        value,
                    } => Some(ValueTest { operator: *operator, case: *case_sensitivity, value }),
                },
            ),
            Component::Root => Self::Root,
            Component::Empty => Self::Empty,
            Component::Scope | Component::ImplicitScope => Self::Scope,
            Component::NonTSPseudoClass(pseudo) => Self::State(pseudo),
            _ => return None,
        })
    }

    fn matches(self, element: ElementWrapper<'_>, context: &mut Context<'_>) -> bool {
        match self {
            Self::Any => true,
            Self::Name(name) => element.has_local_name(name),
            Self::Id(id) => element.has_id(id, CaseSensitivity::CaseSensitive),
            Self::Class(class) => element.has_class(class, CaseSensitivity::CaseSensitive),
            Self::Attribute(name, test) => {
                let operation = test.map_or(AttrSelectorOperation::Exists, |test| {
                    AttrSelectorOperation::WithValue {
                        operator: test.operator,
                        case_sensitivity: to_unconditional_case_sensitivity(test.case, element),
                        value: test.value,
                    }
                });
                element.attr_matches(&NamespaceConstraint::Any, name, &operation)
            }
            Self::Root => element.is_root(),
            Self::Empty => element.is_empty(),
            Self::Scope => context
                .scope_element
                .map_or_else(|| element.is_root(), |scope| element.opaque() == scope),
            Self::State(pseudo) => element.match_non_ts_pseudo_class(pseudo, context),
        }
    }
}

const NODES_PER_WORD: usize = u64::BITS as usize / 2;
const WORDS_PER_BLOCK: usize = 64;

/// A yes, a no or nothing yet for every node, two bits each, in blocks that are allocated on
/// first use so that matching a single element of a large document stays cheap.
#[derive(Default)]
struct Answers(Vec<Option<Box<[u64; WORDS_PER_BLOCK]>>>);

impl Answers {
    /// The block, the word in it and the bit in that word that belong to `id`.
    const fn place(id: NodeId) -> (usize, usize, usize) {
        let word = id.index() / NODES_PER_WORD;
        (word / WORDS_PER_BLOCK, word % WORDS_PER_BLOCK, id.index() % NODES_PER_WORD * 2)
    }

    fn get(&self, id: NodeId) -> Option<bool> {
        let (block, word, shift) = Self::place(id);
        match self.0.get(block)?.as_ref()?[word] >> shift & 0b11 {
            0b01 => Some(false),
            0b10 => Some(true),
            _ => None,
        }
    }

    fn set(&mut self, id: NodeId, answer: bool) {
        let (block, word, shift) = Self::place(id);
        if self.0.len() <= block {
            self.0.resize_with(block + 1, || None);
        }
        let bits: u64 = if answer { 0b10 } else { 0b01 };
        self.0[block].get_or_insert_with(|| Box::new([0; WORDS_PER_BLOCK]))[word] |= bits << shift;
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, fmt::Write as _};

    use super::*;
    use crate::{
        Soup, SoupConfig,
        query::selector::{MAX_COMBINATORS, SIBLING_STEPS, matches_selector_with_caches},
    };

    thread_local!(static STEPS: Cell<usize> = const { Cell::new(0) });

    /// Counts one compound selector tried on an element, or one element passed on a walk.
    pub(super) fn count_step() {
        STEPS.with(|steps| steps.set(steps.get() + 1));
    }

    /// A xorshift generator, so that the differential test repeats exactly.
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 >> 20).unwrap() % n
        }

        fn pick<'a>(&mut self, choices: &[&'a str]) -> &'a str {
            choices[self.below(choices.len())]
        }
    }

    fn tree(rng: &mut Rng, depth: usize, out: &mut String) {
        for _ in 0..rng.below(5) {
            match rng.below(8) {
                0 => out.push_str("<!--c-->"),
                1 => out.push('t'),
                _ => {
                    let tag = rng.pick(&["div", "span", "i", "svg", "input"]);
                    let first = rng.pick(&["", " class='a'", " class='a b'", " id=x"]);
                    let second = rng.pick(&["", " data-k=v", " viewBox=1", " lang=en"]);
                    write!(out, "<{tag}{first}{second}>").unwrap();
                    if tag != "input" {
                        if depth > 0 {
                            tree(rng, depth - 1, out);
                        }
                        write!(out, "</{tag}>").unwrap();
                    }
                }
            }
        }
    }

    fn compound(rng: &mut Rng, depth: usize) -> String {
        const SIMPLE: [&str; 20] = [
            ".a",
            ".b",
            "#x",
            "[data-k]",
            "[data-k=v]",
            "[viewBox]",
            "[data-k^='V' i]",
            ":empty",
            ":first-child",
            ":nth-child(2n+1)",
            ":nth-last-of-type(2)",
            ":only-of-type",
            ":first-of-type",
            ":last-of-type",
            ":only-child",
            ":nth-child(2)",
            ":nth-of-type(2n)",
            ":nth-last-child(-n+2)",
            ":scope",
            ":lang(en)",
        ];
        let mut out = rng.pick(&["*", "div", "span", "i", "", "SVG"]).to_string();
        for _ in 0..rng.below(3) + usize::from(out.is_empty()) {
            let choices = if depth > 0 { SIMPLE.len() + 5 } else { SIMPLE.len() };
            match rng.below(choices).checked_sub(SIMPLE.len()) {
                None => out += rng.pick(&SIMPLE),
                Some(0 | 1) => write!(out, ":not({})", list(rng, depth - 1)).unwrap(),
                Some(2) => write!(out, ":is({})", list(rng, depth - 1)).unwrap(),
                Some(3) => write!(out, ":where({})", list(rng, depth - 1)).unwrap(),
                Some(_) if rng.below(2) == 0 => {
                    let pseudo = rng.pick(&["nth-child", "nth-last-child"]);
                    write!(out, ":{pseudo}(odd of {})", list(rng, depth - 1)).unwrap();
                }
                Some(_) => write!(out, ":has({})", relative_list(rng, depth - 1)).unwrap(),
            }
        }
        out
    }

    fn complex_text(rng: &mut Rng, depth: usize) -> String {
        let mut out = compound(rng, depth);
        for _ in 0..rng.below(4) {
            out += rng.pick(&[" ", " > ", " + ", " ~ "]);
            out += &compound(rng, depth);
        }
        out
    }

    fn list(rng: &mut Rng, depth: usize) -> String {
        let mut out = complex_text(rng, depth);
        for _ in 0..rng.below(3) {
            out += ", ";
            out += &complex_text(rng, depth);
        }
        out
    }

    fn relative_list(rng: &mut Rng, depth: usize) -> String {
        let mut out = String::new();
        for _ in 0..=rng.below(5) / 4 {
            if !out.is_empty() {
                out += ", ";
            }
            out += rng.pick(&["", "> ", "+ ", "~ "]);
            out += &complex_text(rng, depth);
        }
        out
    }

    fn element_ids(doc: &Document) -> Vec<NodeId> {
        doc.nodes().filter(|(_, node)| node.kind.is_element()).map(|(id, _)| id).collect()
    }

    #[test]
    fn test_matcher_agrees_with_matching_one_element_at_a_time() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let (mut queries, mut hits, mut split, mut has_hits) = (0, 0, 0, 0);
        for _ in 0..600 {
            let mut html = String::new();
            tree(&mut rng, 4, &mut html);
            let config = SoupConfig::builder().include_comments(true).build();
            let soup = Soup::parse_with_config(&html, config).unwrap();
            let doc = soup.document();
            let ids = element_ids(doc);

            for _ in 0..20 {
                let query = list(&mut rng, 2);
                // Too many combinators or a `:has()` inside `:has()`.
                let Ok(selectors) = parse_selector(&query) else { continue };
                // What a walk remembers must not depend on the order it is asked in.
                let mut ids = ids.clone();
                if rng.below(2) == 0 {
                    for last in (1..ids.len()).rev() {
                        ids.swap(last, rng.below(last + 1));
                    }
                }
                let scope =
                    (rng.below(2) == 0 && !ids.is_empty()).then(|| ids[rng.below(ids.len())]);
                let mut matcher = Matcher::new(doc, &selectors, scope);
                split += usize::from(
                    matcher.members.iter().flatten().any(|compound| compound.parts.is_some()),
                );
                let mut caches = SelectorCaches::default();
                for &id in &ids {
                    let expected =
                        matches_selector_with_caches(doc, id, &selectors, scope, &mut caches);
                    assert_eq!(matcher.matches(id), expected, "{query}\n{html}\n{id:?}");
                    hits += usize::from(expected);
                    has_hits += usize::from(expected && query.contains(":has("));
                }
                queries += 1;
            }
        }
        assert!(
            queries > 5000 && hits > 5000 && split > 500 && has_hits > 100,
            "{queries} {hits} {split} {has_hits}"
        );
    }

    #[test]
    fn test_a_hit_after_finished_subtrees_answers_only_its_ancestors() {
        let html = "<main><div><section><p></p></section><section><p></p><i></i></\
                    section><section><p><b></b></p></section><section><p></p></section></div></\
                    main>";
        let soup = Soup::parse(html);
        let doc = soup.document();

        for query in [
            ":has(b)",
            ":has(p b)",
            ":has(> p > b)",
            "section:has(~ section b)",
            "section:has(+ section > p b)",
            ":has(~ section > p > b)",
            "p:has(> b) i, :has(i + p)",
        ] {
            let selectors = parse_selector(query).unwrap();
            for reversed in [false, true] {
                let mut ids = element_ids(doc);
                if reversed {
                    ids.reverse();
                }
                let mut matcher = Matcher::new(doc, &selectors, None);
                let mut caches = SelectorCaches::default();
                for id in ids {
                    let expected =
                        matches_selector_with_caches(doc, id, &selectors, None, &mut caches);
                    assert_eq!(matcher.matches(id), expected, "{query} {id:?}");
                }
            }
        }
    }

    #[test]
    fn test_positions_by_type_ignore_case_in_xml() {
        let soup = Soup::parse_xml("<r><a/><b/><A/><a/></r>", SoupConfig::default()).unwrap();
        let doc = soup.document();

        for query in ["a:nth-of-type(2)", "a:nth-last-of-type(2)", ":only-of-type"] {
            let selectors = parse_selector(query).unwrap();
            let mut matcher = Matcher::new(doc, &selectors, None);
            let mut caches = SelectorCaches::default();
            for id in element_ids(doc) {
                let expected = matches_selector_with_caches(doc, id, &selectors, None, &mut caches);
                assert_eq!(matcher.matches(id), expected, "{query} {id:?}");
            }
        }
    }

    /// The steps that matching every element of `html` takes, sibling steps included, and the
    /// number of elements.
    fn steps(html: &str, selector: &str) -> (usize, usize) {
        let soup = Soup::parse(html);
        let ids = element_ids(soup.document());
        steps_over(soup.document(), selector, &ids)
    }

    fn steps_over(doc: &Document, selector: &str, ids: &[NodeId]) -> (usize, usize) {
        let selectors = parse_selector(selector).unwrap();
        let mut matcher = Matcher::new(doc, &selectors, None);

        STEPS.set(0);
        SIBLING_STEPS.set(0);
        for &id in ids {
            matcher.matches(id);
        }
        (STEPS.get() + SIBLING_STEPS.get(), ids.len())
    }

    #[test]
    fn test_steps_of_has_and_of_s_grow_with_the_number_of_elements_only() {
        let siblings = format!("<h1></h1>{}<p><a></a></p><h1></h1>", "<p></p>".repeat(2000));
        let nested = format!("{}{}", "<div>".repeat(400), "<p></p>".repeat(2000));
        let wide = format!("{}<h2></h2>", "<section><p></p></section>".repeat(1000));

        for (html, selector, compounds) in [
            (&siblings, "p:nth-child(2 of h1 ~ p)", 3),
            (&siblings, ":is(h1 ~ p):has(a)", 4),
            (&siblings, "p:has(~ h1)", 2),
            (&siblings, "p:is(h1 ~ p):nth-child(1 of p)", 4),
            (&siblings, "p:nth-last-child(1 of h1 ~ p:has(~ h1))", 4),
            (&siblings, "p:has(~ p a)", 3),
            (&siblings, "p:has(~ h2 ~ h1)", 3),
            (&siblings, "p:has(+ p ~ h2)", 3),
            (&siblings, "p:has(~ p + h2)", 3),
            (&nested, "div:has(h2)", 2),
            (&nested, "div:has(> p ~ h2)", 3),
            (&nested, "div:has(div div h2)", 4),
            (&nested, "div:has(div > p + h2)", 4),
            (&nested, "div:has(zz p)", 3),
            (&nested, "p:nth-child(2 of div p)", 3),
            (&wide, "section:has(~ h2)", 2),
            (&wide, ":has(~ section p)", 3),
            (&wide, ":has(section ~ section > p)", 4),
            (&wide, "section:nth-child(2 of :has(p))", 3),
        ] {
            let soup = Soup::parse(html);
            let mut ids = element_ids(soup.document());
            for order in ["forward", "backward"] {
                let (steps, elements) = steps_over(soup.document(), selector, &ids);
                assert!(
                    steps <= 6 * compounds * elements,
                    "{selector} {order}: {steps} for {elements}"
                );
                ids.reverse();
            }
        }
    }

    #[test]
    fn test_steps_grow_with_the_number_of_elements_only() {
        let siblings = format!("<h1></h1>{}", "<p></p>".repeat(2000));
        let nested = format!("{}{}", "<div>".repeat(400), "<p></p>".repeat(2000));

        for (html, selector, compounds) in [
            (&siblings, "h1 ~ p", 2),
            (&siblings, "h2 ~ p", 2),
            (&siblings, "p:not(h1 ~ p)", 3),
            (&siblings, "p:is(h2 ~ p, p ~ h2)", 5),
            (&siblings, "[zz] ~ h2 ~ p", 3),
            (&siblings, "h2 + p ~ p", 3),
            (&nested, "[zz] p", 2),
            (&nested, ".zz div p", 3),
            (&nested, "div:empty p", 2),
            (&nested, "h2 > div p", 3),
            (&nested, "p:where(:not(.zz p))", 4),
            (&nested, "p:not(.zz p):nth-child(odd)", 3),
        ] {
            let (steps, elements) = steps(html, selector);
            assert!(steps <= 6 * compounds * elements, "{selector}: {steps} for {elements}");
        }
    }

    #[test]
    fn test_counting_positions_takes_linear_steps() {
        let headings = format!("{}<p></p>", "<h2 class='a'></h2>".repeat(2000));
        let items = format!("{}<h2></h2>", "<li><a></a></li>".repeat(2000));
        let names = (0..2000).fold(String::new(), |mut html, n| {
            write!(html, "<x{n}></x{n}>").unwrap();
            html
        });

        for (html, selector, compounds) in [
            (&headings, "h2:first-of-type ~ p", 2),
            (&headings, "h2:nth-of-type(2) ~ p", 2),
            (&headings, "h2:nth-last-of-type(5000) ~ p", 2),
            (&headings, "h2:nth-last-child(5000) ~ p", 2),
            (&headings, "h2:only-of-type ~ p", 2),
            (&headings, "h2:nth-child(2 of .a) ~ p", 2),
            (&headings, "h2:nth-last-child(5000 of .a) ~ p", 2),
            (&headings, "h2:nth-child(2 of :first-of-type) ~ p", 2),
            (&headings, ":is(h2:first-of-type) ~ p", 2),
            (&headings, ":not(:nth-child(n+2)) ~ p", 2),
            (&headings, "p:is(h2:nth-child(2) ~ p)", 3),
            (&items, "li:nth-child(2) ~ h2", 2),
            (&items, "li:nth-child(2):has(a) ~ h2", 2),
            (&names, "*:first-of-type", 1),
            (&names, "*:nth-last-of-type(2)", 1),
        ] {
            let (steps, elements) = steps(html, selector);
            assert!(steps <= 6 * compounds * elements, "{selector}: {steps} for {elements}");
        }
    }

    #[test]
    fn test_only_a_plain_of_s_leaves_one_element_to_the_selectors_crate() {
        let needs =
            |selector| parse_selector(selector).unwrap().slice().iter().any(needs_matcher_for_one);

        for selector in
            [":nth-child(2 of .a)", ":not(:nth-last-child(odd of p:not(.b), [c]))", "p:first-child"]
        {
            assert!(!needs(selector), "{selector}");
        }
        for selector in [
            "a b",
            ":has(a)",
            ":is(p:has(a))",
            ":nth-child(2 of a b)",
            ":nth-child(2 of :has(a))",
            ":nth-child(2 of :is(:first-of-type))",
            ":nth-child(2 of :nth-child(1 of p))",
            ":is(:nth-child(2 of h1 ~ p))",
        ] {
            assert!(needs(selector), "{selector}");
        }
    }

    #[test]
    fn test_of_s_counts_no_further_than_the_element() {
        let soup = Soup::parse(&"<p></p>".repeat(2000));
        let doc = soup.document();
        let ids = element_ids(doc);
        let paragraphs: Vec<_> = ids
            .into_iter()
            .filter(|&id| ElementWrapper::new(doc, id).tag_name() == Some("p"))
            .collect();

        for (selector, at) in [
            ("p:nth-child(1 of p)", paragraphs[0]),
            ("p:nth-last-child(1 of p)", paragraphs[paragraphs.len() - 1]),
        ] {
            let (steps, _) = steps_over(doc, selector, &[at]);
            assert!(steps <= 4, "{selector}: {steps}");
        }
    }

    #[test]
    fn test_members_of_a_list_count_the_siblings_together() {
        let html = "<p></p>".repeat(2000);

        for member in [":nth-child(9999)", "p:nth-last-of-type(9999)", "p:not(:nth-child(-n+9999))"]
        {
            let (_, elements) = steps(&html, &[member; 40].join(", "));

            let walked = SIBLING_STEPS.get();
            assert!(walked <= 2 * elements, "{member}: {walked} sibling steps for {elements}");
        }
    }

    /// Runs `test` with a stack smaller than the default of test and worker threads.
    fn on_a_small_stack(test: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new().stack_size(1 << 20).spawn(test).unwrap().join().unwrap();
    }

    /// A selector with `combinators` combinators, plain and nested.
    fn chains(combinators: usize) -> [String; 5] {
        let chain = |combinators: usize| format!("div{}", " div".repeat(combinators));
        [
            chain(combinators),
            format!("div:is({})", chain(combinators)),
            format!("div:not(div > {})", chain(combinators - 1)),
            format!("div:has({})", chain(combinators - 1)),
            format!("div:nth-child(odd of {})", chain(combinators)),
        ]
    }

    #[test]
    fn test_the_most_combinators_match_on_a_small_stack() {
        on_a_small_stack(|| {
            let html = "<div>".repeat(MAX_COMBINATORS + 10);
            let soup = Soup::parse(&html);

            for selector in chains(MAX_COMBINATORS) {
                assert!(soup.find_all(&selector).is_ok(), "{selector}");
            }
            assert_eq!(soup.find_all(&chains(MAX_COMBINATORS)[0]).unwrap().len(), 10);
        });
    }

    #[test]
    fn test_has_with_the_most_combinators_matches_on_a_small_stack() {
        on_a_small_stack(|| {
            let nested = "<div>".repeat(MAX_COMBINATORS + 10);
            let siblings = "<p></p>".repeat(MAX_COMBINATORS + 10);

            for (html, tag, combinator) in [
                (&nested, "div", " "),
                (&nested, "div", " > "),
                (&siblings, "p", " + "),
                (&siblings, "p", " ~ "),
            ] {
                let chain = vec![tag; MAX_COMBINATORS].join(combinator);
                let selector = format!("{tag}:has({} {chain})", combinator.trim());

                let found = Soup::parse(html).find_all(&selector).unwrap().len();

                assert_eq!(found, 10, "{combinator:?}");
            }
        });
    }

    #[test]
    fn test_the_deepest_nesting_of_of_s_matches_on_a_small_stack() {
        on_a_small_stack(|| {
            let nest = |levels: usize| {
                format!("{}p{}", ":nth-child(1 of ".repeat(levels), ")".repeat(levels))
            };
            let deepest =
                (1..1000).take_while(|&levels| parse_selector(&nest(levels)).is_ok()).last();
            let soup = Soup::parse("<p></p><p></p>");

            let found = soup.find_all(&nest(deepest.unwrap())).unwrap();

            assert_eq!(found.len(), 1);
        });
    }

    #[test]
    fn test_one_combinator_too_many_is_invalid() {
        on_a_small_stack(|| {
            let split = format!("a{0}, a{0} b", " a".repeat(MAX_COMBINATORS / 2));
            for selector in chains(MAX_COMBINATORS + 1).into_iter().chain([split]) {
                let error = parse_selector(&selector).unwrap_err();

                assert!(
                    error.to_string().contains("too many combinators, the limit is 256"),
                    "{error}"
                );
                let span = error.span().unwrap();
                assert_eq!((span.start.offset, span.end.offset), (0, selector.len()));
            }
        });
    }
}
