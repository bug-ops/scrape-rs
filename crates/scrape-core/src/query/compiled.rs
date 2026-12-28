//! Pre-compiled CSS selectors for efficient repeated matching.

use selectors::{
    SelectorList,
    parser::{Component, RelativeSelector, Selector},
};

use super::{
    QueryResult,
    find::Lookup,
    selector::{ScrapeSelector, parse_selector},
};

/// A pre-compiled CSS selector for efficient repeated matching.
///
/// Compiled selectors avoid the overhead of parsing the selector string on each query.
/// They can be reused across multiple documents and queries. A document-wide query for a bare
/// `#id` or `.class` is answered from the document index, as with a selector string.
///
/// # Examples
///
/// ```rust
/// use scrape_core::{Soup, query::CompiledSelector};
///
/// let selector = CompiledSelector::compile("div.item > span").unwrap();
/// let soup = Soup::parse("<div class='item'><span>A</span></div>");
///
/// let results = soup.select_compiled(&selector);
/// assert_eq!(results.len(), 1);
/// ```
///
/// # Cost of `:has()`
///
/// The time a selector with `:has()` takes can grow faster than quadratically with the number of
/// elements, above all with sibling combinators inside it. Weigh that before accepting selectors
/// from untrusted input.
#[derive(Debug, Clone)]
pub struct CompiledSelector {
    selector_list: SelectorList<ScrapeSelector>,
    source: String,
    lookup: Lookup<Box<str>>,
}

impl CompiledSelector {
    /// Compiles a CSS selector string.
    ///
    /// # Errors
    ///
    /// Returns [`QueryError::InvalidSelector`](crate::QueryError::InvalidSelector) if the selector
    /// syntax is invalid.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::query::CompiledSelector;
    ///
    /// let selector = CompiledSelector::compile("div.container > span").unwrap();
    /// assert_eq!(selector.source(), "div.container > span");
    /// ```
    pub fn compile(selector: &str) -> QueryResult<Self> {
        let selector_list = parse_selector(selector)?;
        let lookup = Lookup::of(selector).into_owned();
        Ok(Self { selector_list, source: selector.to_string(), lookup })
    }

    /// Returns the underlying selector list for matching.
    #[must_use]
    pub(crate) fn selector_list(&self) -> &SelectorList<ScrapeSelector> {
        &self.selector_list
    }

    /// How a document-wide query for this selector finds its matches.
    pub(super) fn lookup(&self) -> &Lookup<Box<str>> {
        &self.lookup
    }

    /// Whether matching an element looks beyond its own name and attributes.
    ///
    /// True for a selector with a combinator or with a pseudo-class that depends on other nodes,
    /// such as `:first-child`, `:root` or `:has()`, at any nesting level. A selector for which
    /// this is false can be decided from a start tag alone.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::query::CompiledSelector;
    ///
    /// assert!(!CompiledSelector::compile("a.external[href]:not(.local)")?.depends_on_tree());
    /// assert!(CompiledSelector::compile("li:is(ul > li)")?.depends_on_tree());
    /// # Ok::<(), scrape_core::QueryError>(())
    /// ```
    #[must_use]
    pub fn depends_on_tree(&self) -> bool {
        self.selector_list.slice().iter().any(depends_on_tree)
    }

    /// Returns the original selector string.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use scrape_core::query::CompiledSelector;
    ///
    /// let selector = CompiledSelector::compile("div").unwrap();
    /// assert_eq!(selector.source(), "div");
    /// ```
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
}

/// The selectors written inside `:is()`, `:where()`, `:not()`, `:has()` or `of S`.
pub(super) fn nested_selectors(
    component: &Component<ScrapeSelector>,
) -> impl Iterator<Item = &Selector<ScrapeSelector>> {
    let (plain, relative): (&[Selector<ScrapeSelector>], &[RelativeSelector<ScrapeSelector>]) =
        match component {
            Component::Is(list) | Component::Where(list) | Component::Negation(list) => {
                (list.slice(), &[])
            }
            Component::NthOf(data) => (data.selectors(), &[]),
            Component::Has(list) => (&[], list),
            _ => (&[], &[]),
        };
    plain.iter().chain(relative.iter().map(|relative| &relative.selector))
}

fn depends_on_tree(selector: &Selector<ScrapeSelector>) -> bool {
    selector.iter_raw_match_order().any(|component| match component {
        Component::Combinator(_)
        | Component::Root
        | Component::Empty
        | Component::Scope
        | Component::ImplicitScope
        | Component::Nth(_)
        | Component::NthOf(_)
        | Component::Has(_) => true,
        Component::NonTSPseudoClass(pseudo) => pseudo.depends_on_tree(),
        _ => nested_selectors(component).any(depends_on_tree),
    })
}

/// Compiles a CSS selector string (convenience function).
///
/// This is equivalent to [`CompiledSelector::compile`].
///
/// # Errors
///
/// Returns [`QueryError::InvalidSelector`](crate::QueryError::InvalidSelector) if the selector
/// syntax is invalid.
///
/// # Examples
///
/// ```rust
/// use scrape_core::query::compile_selector;
///
/// let selector = compile_selector("div > span").unwrap();
/// ```
pub fn compile_selector(selector: &str) -> QueryResult<CompiledSelector> {
    CompiledSelector::compile(selector)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_depends_on_tree_looks_into_nested_lists() {
        let depends = |selector| CompiledSelector::compile(selector).unwrap().depends_on_tree();

        for selector in [
            "a b",
            "a, b > c",
            "p:first-child",
            "p:nth-of-type(2)",
            ":root",
            "div:empty",
            ":scope",
            "div:has(p)",
            "p:nth-child(1 of .a)",
            ":is(.a, ul li)",
            ":where(:first-child)",
            "p:not(div p)",
            "input:disabled",
            "p:not(:lang(en))",
            "p:-scrape-contains('x')",
        ] {
            assert!(depends(selector), "{selector}");
        }
        for selector in ["*", "a#b.c[d]", "a, b", ":is(.a, p)", "p:not(.a, [b])", "a:link:checked"]
        {
            assert!(!depends(selector), "{selector}");
        }
    }

    #[test]
    fn test_compile_valid_selector() {
        let selector = CompiledSelector::compile("div.class > span").unwrap();
        assert_eq!(selector.source(), "div.class > span");
    }

    #[test]
    fn test_compile_invalid_selector_returns_error() {
        let result = CompiledSelector::compile("[");
        assert!(result.is_err());
    }

    #[test]
    fn test_compile_selector_function() {
        let selector = compile_selector("div").unwrap();
        assert_eq!(selector.source(), "div");
    }

    #[test]
    fn test_selector_list_accessor() {
        let selector = CompiledSelector::compile("span").unwrap();
        assert_eq!(selector.selector_list().slice().len(), 1);
    }

    #[test]
    fn test_clone() {
        let selector = CompiledSelector::compile("div").unwrap();
        let cloned = selector.clone();
        assert_eq!(selector.source(), cloned.source());
    }
}
