//! Selector explanation and performance analysis.

use selectors::parser::Component;

use super::{
    CompiledSelector, QueryResult, compiled::nested_selectors, find::Lookup,
    selector::ScrapeSelector, specificity::Specificity,
};
use crate::dom::Document;

/// Performance hint for selector optimization.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum OptimizationHint {
    /// Selector is already optimal.
    Optimal,
    /// Selector is too broad, consider being more specific.
    TooBroad {
        /// Reason why the selector is too broad.
        reason: String,
    },
    /// Universal selector (*) should be avoided.
    AvoidUniversalSelector,
    /// Consider caching this compiled selector.
    CacheSelector,
}

/// Detailed explanation of a CSS selector.
#[derive(Debug, Clone)]
pub struct SelectorExplanation {
    /// The original selector string.
    pub source: String,
    /// Parsed specificity; for a selector list, the highest one in the list.
    pub specificity: Specificity,
    /// Human-readable description of what the selector matches.
    pub description: String,
    /// Performance characteristics.
    pub performance_notes: Vec<String>,
    /// Optimization suggestions.
    pub hints: Vec<OptimizationHint>,
    /// Estimated match count (if document provided).
    pub estimated_matches: Option<usize>,
}

impl SelectorExplanation {
    /// Creates a new selector explanation by analyzing the selector.
    ///
    /// # Performance
    ///
    /// This function is O(n) where n is the selector length.
    /// Target: <1ms for typical selectors.
    #[must_use]
    pub fn analyze(selector: &CompiledSelector) -> Self {
        let specificity = calculate_specificity(selector);
        let structure = Structure::of(selector);
        let description = generate_description(selector.source(), &structure);
        let (performance_notes, hints) = analyze_performance(selector, &structure);

        Self {
            source: selector.source().to_string(),
            specificity,
            description,
            performance_notes,
            hints,
            estimated_matches: None,
        }
    }

    /// Creates explanation with estimated match count from a document.
    #[must_use]
    pub fn analyze_with_document(selector: &CompiledSelector, doc: &Document) -> Self {
        let mut explanation = Self::analyze(selector);
        explanation.estimated_matches = Some(count_matches(selector, doc));
        explanation
    }

    /// Formats the explanation for human-readable output.
    #[must_use]
    pub fn format(&self) -> String {
        use std::fmt::Write;

        let mut output = String::new();
        let source = &self.source;
        let specificity = &self.specificity;
        let description = &self.description;

        let _ = writeln!(output, "Selector: {source}");
        let _ = writeln!(output, "Specificity: {specificity}");
        let _ = writeln!(output, "Description: {description}");

        if let Some(count) = self.estimated_matches {
            let _ = writeln!(output, "Estimated matches: {count}");
        }

        if !self.performance_notes.is_empty() {
            output.push_str("\nPerformance:\n");
            for note in &self.performance_notes {
                let _ = writeln!(output, "  - {note}");
            }
        }

        if !self.hints.is_empty() {
            output.push_str("\nOptimization hints:\n");
            for hint in &self.hints {
                let hint_str = format_hint(hint);
                let _ = writeln!(output, "  - {hint_str}");
            }
        }

        output
    }
}

// Internal functions for analysis

/// The highest specificity in the list, as `selectors` computes it.
fn calculate_specificity(selector: &CompiledSelector) -> Specificity {
    // One 10-bit field per count, ids highest, so the packed values order like the triples.
    const FIELD: u32 = (1 << 10) - 1;

    let packed = selector
        .selector_list()
        .slice()
        .iter()
        .map(selectors::parser::Selector::specificity)
        .max()
        .unwrap_or_default();

    Specificity::new(packed >> 20, (packed >> 10) & FIELD, packed & FIELD)
}

/// What the combinators and simple selectors of a parsed selector list look like.
#[derive(Default)]
struct Structure {
    descendant: usize,
    child: usize,
    next_sibling: usize,
    later_sibling: usize,
    universal: bool,
    /// Compound count of the longest complex selector.
    depth: usize,
    lone: Option<Lone>,
}

/// A list consisting of exactly one `#id` or `.class`.
enum Lone {
    Id(String),
    Class(String),
}

impl Structure {
    fn of(selector: &CompiledSelector) -> Self {
        use selectors::parser::Combinator;

        let mut structure = Self::default();
        let list = selector.selector_list().slice();
        for complex in list {
            let mut depth = 1;
            for component in complex.iter_raw_match_order() {
                let Component::Combinator(combinator) = component else {
                    structure.visit(component);
                    continue;
                };
                depth += 1;
                match combinator {
                    Combinator::Descendant => structure.descendant += 1,
                    Combinator::Child => structure.child += 1,
                    Combinator::NextSibling => structure.next_sibling += 1,
                    Combinator::LaterSibling => structure.later_sibling += 1,
                    _ => {}
                }
            }
            structure.depth = structure.depth.max(depth);
        }

        if let [only] = list {
            let mut components = only.iter_raw_match_order();
            structure.lone = match (components.next(), components.next()) {
                (Some(Component::ID(id)), None) => Some(Lone::Id(id.as_str().to_owned())),
                (Some(Component::Class(class)), None) => {
                    Some(Lone::Class(class.as_str().to_owned()))
                }
                _ => None,
            };
        }
        structure
    }

    /// Looks for `*` in a simple selector and the lists nested in it. The combinators of nested
    /// lists do not describe the elements matched, so they are not counted.
    fn visit(&mut self, component: &Component<ScrapeSelector>) {
        self.universal |= matches!(component, Component::ExplicitUniversalType);
        for nested in nested_selectors(component) {
            nested.iter_raw_match_order().for_each(|inner| self.visit(inner));
        }
    }
}

fn generate_description(source: &str, structure: &Structure) -> String {
    match &structure.lone {
        Some(Lone::Id(id)) => format!("Element with ID '{id}'"),
        Some(Lone::Class(class)) => format!("Elements with class '{class}'"),
        None if structure.child > 0 => "Elements matching a child selector".to_string(),
        None if structure.descendant > 0 => "Elements matching a descendant selector".to_string(),
        None if structure.next_sibling > 0 => {
            "Elements matching an adjacent sibling selector".to_string()
        }
        None if structure.later_sibling > 0 => {
            "Elements matching a general sibling selector".to_string()
        }
        None => format!("Elements matching '{source}'"),
    }
}

fn analyze_performance(
    selector: &CompiledSelector,
    structure: &Structure,
) -> (Vec<String>, Vec<OptimizationHint>) {
    let mut notes = Vec::new();
    let mut hints = Vec::new();

    if structure.universal {
        notes.push("Contains universal selector - may be slow on large documents".to_string());
        hints.push(OptimizationHint::AvoidUniversalSelector);
    }

    let depth = structure.depth;
    if depth > 3 {
        notes.push(format!("Deep descendant chain ({depth} levels) - consider simplifying"));
        hints.push(OptimizationHint::TooBroad {
            reason: "Deep nesting requires traversing many ancestors".to_string(),
        });
    }

    let indexed = match selector.lookup() {
        Lookup::Id(_) => Some("ID"),
        Lookup::Class(_) => Some("Class"),
        Lookup::Scan => None,
    };
    if let Some(kind) = indexed {
        notes.push(format!("{kind} selector - uses fast indexed lookup"));
        hints.push(OptimizationHint::Optimal);
    }

    if selector.source().len() > 30 || depth > 2 {
        hints.push(OptimizationHint::CacheSelector);
    }

    if structure.descendant > 0 && structure.child == 0 {
        notes.push(
            "Uses descendant combinator - child combinator (>) may be faster for direct children"
                .to_string(),
        );
    }

    (notes, hints)
}

fn count_matches(selector: &CompiledSelector, doc: &Document) -> usize {
    use super::find_all_compiled;
    find_all_compiled(doc, selector).len()
}

fn format_hint(hint: &OptimizationHint) -> String {
    match hint {
        OptimizationHint::Optimal => "Selector is already optimal".to_string(),
        OptimizationHint::TooBroad { reason } => format!("Too broad: {reason}"),
        OptimizationHint::AvoidUniversalSelector => {
            "Avoid universal selector (*) for better performance".to_string()
        }
        OptimizationHint::CacheSelector => {
            "Consider caching this compiled selector for reuse".to_string()
        }
    }
}

/// Convenience function to explain a selector string.
///
/// # Errors
///
/// Returns `QueryError::InvalidSelector` if the selector is invalid.
pub fn explain(selector: &str) -> QueryResult<SelectorExplanation> {
    let compiled = CompiledSelector::compile(selector)?;
    Ok(SelectorExplanation::analyze(&compiled))
}

/// Explains a selector with match count from a document.
///
/// # Errors
///
/// Returns `QueryError::InvalidSelector` if the selector is invalid.
pub fn explain_with_document(selector: &str, doc: &Document) -> QueryResult<SelectorExplanation> {
    let compiled = CompiledSelector::compile(selector)?;
    Ok(SelectorExplanation::analyze_with_document(&compiled, doc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_specificity_calculation() {
        let selector = CompiledSelector::compile("#id .class tag").unwrap();
        let explanation = SelectorExplanation::analyze(&selector);
        assert_eq!(explanation.specificity.ids, 1);
        assert_eq!(explanation.specificity.classes, 1);
        assert_eq!(explanation.specificity.elements, 1);
    }

    #[test]
    fn test_explain_performance_hint_universal() {
        let explanation = explain("*").unwrap();
        assert!(explanation.hints.contains(&OptimizationHint::AvoidUniversalSelector));
    }

    #[test]
    fn test_explain_id_selector_optimal() {
        let explanation = explain("#myid").unwrap();
        assert!(explanation.hints.contains(&OptimizationHint::Optimal));
    }

    #[test]
    fn test_explain_class_selector_optimal() {
        let explanation = explain(".item").unwrap();
        assert!(explanation.hints.contains(&OptimizationHint::Optimal));
        assert_eq!(explanation.performance_notes, ["Class selector - uses fast indexed lookup"]);
    }

    #[test]
    fn test_explain_deep_nesting() {
        let explanation = explain("div span p a").unwrap();
        assert!(explanation.hints.iter().any(|h| matches!(h, OptimizationHint::TooBroad { .. })));
    }

    #[test]
    fn test_explain_cache_suggestion() {
        let explanation = explain("div.container > ul.list > li.item:first-child").unwrap();
        assert!(explanation.hints.contains(&OptimizationHint::CacheSelector));
    }

    #[test]
    fn test_description_generation() {
        let id_sel = explain("#test").unwrap();
        assert!(id_sel.description.contains("ID"));

        let class_sel = explain(".test").unwrap();
        assert!(class_sel.description.contains("class"));

        let descendant_sel = explain("div span").unwrap();
        assert!(descendant_sel.description.contains("descendant"));

        let child_sel = explain("div > span").unwrap();
        assert!(child_sel.description.contains("child"));
    }

    #[test]
    fn test_format_output() {
        let explanation = explain("div.test").unwrap();
        let formatted = explanation.format();

        assert!(formatted.contains("Selector:"));
        assert!(formatted.contains("Specificity:"));
        assert!(formatted.contains("Description:"));
    }

    #[test]
    fn test_explain_invalid_selector() {
        let result = explain(":::");
        assert!(result.is_err());
    }

    #[test]
    fn test_explain_under_1ms() {
        use std::time::Instant;

        let start = Instant::now();
        for _ in 0..1000 {
            let _ = explain("div.container > ul.list > li.item:first-child");
        }
        let elapsed = start.elapsed();

        assert!(
            elapsed.as_micros() / 1000 < 1000,
            "explain() should be <1ms per call, got {}μs average",
            elapsed.as_micros() / 1000
        );
    }

    #[test]
    fn test_universal_selector_is_found_in_nested_lists() {
        let explanation = explain("div:is(.a, :has(> *))").unwrap();

        assert!(explanation.hints.contains(&OptimizationHint::AvoidUniversalSelector));
        assert!(!explanation.hints.contains(&OptimizationHint::Optimal));
    }

    #[test]
    fn test_escaped_id_is_not_reported_as_indexed() {
        let explanation = explain("#foo\\@bar").unwrap();
        assert!(!explanation.hints.contains(&OptimizationHint::Optimal));
    }

    #[test]
    fn test_sibling_combinators_are_described() {
        let adjacent = explain("h1 + p").unwrap();
        assert_eq!(adjacent.description, "Elements matching an adjacent sibling selector");

        let general = explain("h1 ~ p").unwrap();
        assert_eq!(general.description, "Elements matching a general sibling selector");
    }

    #[test]
    fn test_sibling_chain_depth_drives_hints() {
        for selector in ["a + b + c + d", "a ~ b ~ c ~ d"] {
            let hints = explain(selector).unwrap().hints;
            assert!(hints.contains(&OptimizationHint::CacheSelector), "{selector}");
            assert!(
                hints.iter().any(|h| matches!(h, OptimizationHint::TooBroad { .. })),
                "{selector}"
            );
        }
        assert_eq!(explain("a + b").unwrap().hints, []);
    }
}
