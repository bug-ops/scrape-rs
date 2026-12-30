//! Why a run or one of its inputs failed, and how that is reported.

use std::{fmt, io};

use scrape_core::{ParseError, QueryError};
use serde::Serialize;

use crate::{
    args::ErrorFormat,
    terminal::{report, report_json},
};

/// Why a run, or one of its inputs, failed. The variant is the `kind` of `--error-format json`.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    /// The command line asks for something that cannot be run.
    #[error("{0}")]
    Usage(String),
    /// A selector is invalid or not supported.
    #[error("{0}")]
    Selector(Box<SelectorFailure>),
    /// An input cannot be read or decoded.
    #[error("{0:#}")]
    Input(anyhow::Error),
    /// A URL could not be fetched. The message never contains it.
    #[cfg(feature = "url")]
    #[error("{0:#}")]
    Fetch(anyhow::Error),
    /// An input is over a limit of the parser.
    #[error("{0:#}")]
    Limit(anyhow::Error),
    /// The results cannot be written.
    #[error("{0}")]
    Output(io::Error),
}

/// A rejected selector.
#[derive(Debug)]
pub struct SelectorFailure {
    message: String,
    column: Option<usize>,
    hint: Option<String>,
}

impl fmt::Display for SelectorFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Failure {
    /// The failure of compiling `selector`, described by `context`.
    pub fn invalid_selector(
        selector: &str,
        context: impl fmt::Display,
        error: &QueryError,
    ) -> Self {
        Self::selector(selector, format!("{context}: {error}"), error.column())
    }

    /// A rejected `selector`, with a hint if it spells a common idiom that is not CSS.
    pub fn selector(selector: &str, message: String, column: Option<usize>) -> Self {
        Self::Selector(Box::new(SelectorFailure { message, column, hint: hint(selector) }))
    }

    /// An input that cannot be read or decoded.
    pub fn input(error: impl Into<anyhow::Error>) -> Self {
        Self::Input(error.into())
    }

    /// A document the parser refused: over one of its limits, or unreadable.
    pub fn parse(error: ParseError) -> Self {
        let limit = matches!(
            error,
            ParseError::MaxDepthExceeded { .. }
                | ParseError::TooManyAttributes { .. }
                | ParseError::TooManyNodes { .. }
        );
        if limit { Self::Limit(error.into()) } else { Self::Input(error.into()) }
    }

    const fn kind(&self) -> &'static str {
        match self {
            Self::Usage(_) => "usage",
            Self::Selector(_) => "selector",
            Self::Input(_) => "input",
            #[cfg(feature = "url")]
            Self::Fetch(_) => "fetch",
            Self::Limit(_) => "limit",
            Self::Output(_) => "output",
        }
    }

    fn selector_details(&self) -> (Option<usize>, Option<&str>) {
        match self {
            Self::Selector(failure) => (failure.column, failure.hint.as_deref()),
            _ => (None, None),
        }
    }

    /// Prints the failure of the run, or of the input `file`, on stderr.
    pub fn print(&self, format: ErrorFormat, file: Option<&str>) {
        let (column, hint) = self.selector_details();
        match format {
            ErrorFormat::Text => {
                let hint =
                    fmt::from_fn(|f| hint.map_or(Ok(()), |hint| write!(f, "\nHint: {hint}")));
                match file {
                    Some(file) => report(format_args!("{file}: {self}{hint}")),
                    None => report(format_args!("Error: {self}{hint}")),
                }
            }
            ErrorFormat::Json => {
                let document =
                    Report { kind: self.kind(), message: self.to_string(), file, column, hint };
                match serde_json::to_string(&document) {
                    Ok(json) => report_json(&json),
                    Err(e) => report(format_args!("Error: cannot report an error: {e}")),
                }
            }
        }
    }
}

/// The object `--error-format json` prints.
#[derive(Serialize)]
struct Report<'a> {
    kind: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    column: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<&'a str>,
}

/// What to write instead of an idiom of another selector language.
fn hint(selector: &str) -> Option<String> {
    let lower = selector.trim().to_ascii_lowercase();
    if lower.starts_with('/') && !lower.starts_with("/*") {
        return Some("XPath is not supported: write a CSS selector, such as `div a`".into());
    }
    if let Some((_, rest)) = lower.split_once("::attr(") {
        // The name as it was typed, not lowercased.
        let start = selector.trim().len() - rest.len();
        let name = selector.trim()[start..].split(')').next().unwrap_or_default();
        let name = name.trim().trim_matches(['"', '\'']);
        return Some(format!(
            "`::attr()` is not CSS: print the attribute with `-a {name}`, or with an `@{name}` \
             suffix on an `--each` field"
        ));
    }
    if lower.contains("::text") {
        return Some("`::text` is not CSS: the text of each match is printed by default".into());
    }
    if lower.contains(":contains(") {
        return Some("use `:-scrape-contains(\"text\")` instead of `:contains()`".into());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_common_idioms_get_a_hint() {
        for (selector, mention) in [
            ("a::attr(Data-Id)", "`-a Data-Id`"),
            ("a::ATTR( 'href' )", "`-a href`"),
            ("p::text", "by default"),
            ("p:contains(x)", ":-scrape-contains("),
            (" //div[@id]", "XPath"),
        ] {
            let found = hint(selector).unwrap_or_default();

            assert!(found.contains(mention), "{selector}: {found}");
        }
        for selector in ["a[", "/* c */ p", "p:-scrape-contains(x)", "a::before"] {
            assert_eq!(hint(selector), None, "{selector}");
        }
    }

    #[test]
    fn test_only_passed_limits_are_of_the_limit_kind() {
        let limit = ParseError::MaxDepthExceeded { max_depth: 1, line: 1 };

        assert_eq!(Failure::parse(limit).kind(), "limit");
        assert_eq!(Failure::parse(ParseError::EmptyInput).kind(), "input");
    }
}
