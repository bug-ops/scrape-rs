//! CLI argument parsing using clap derive.

use std::{collections::HashSet, path::PathBuf};

use clap::{Parser, ValueEnum};

/// One day. Far larger values overflow the deadline arithmetic of the HTTP client.
#[cfg(feature = "url")]
const MAX_TIMEOUT_SECS: u64 = 86_400;

/// High-performance HTML extraction tool.
///
/// Extract data from HTML using CSS selectors. Supports multiple output
/// formats and parallel processing of multiple files.
#[derive(Parser, Debug)]
#[command(name = "scrape")]
#[command(author, version, about, long_about = None)]
#[command(after_help = "EXAMPLES:
    scrape 'h1' page.html              Extract h1 text
    scrape -o json 'a[href]' page.html Extract links as JSON
    scrape -a href 'a' page.html       Extract href attributes
    curl url | scrape 'title'          Extract from stdin
    scrape -s title='h1' -s links='a' page.html
")]
#[expect(clippy::struct_excessive_bools, reason = "each bool is an independent command-line flag")]
pub struct Args {
    /// CSS selector for extraction.
    ///
    /// If not provided, --select must be used instead.
    /// Ignored with --select: then every positional argument is an input file.
    #[arg(value_name = "SELECTOR")]
    pub selector: Option<String>,

    /// Input HTML files.
    ///
    /// If not provided, reads from stdin.
    #[arg(value_name = "FILES")]
    pub files: Vec<PathBuf>,

    /// Named selector extraction (can be repeated).
    ///
    /// Format: NAME=SELECTOR
    /// Example: -s title='h1' -s links='a\[href\]'
    #[arg(short = 's', long = "select", value_name = "NAME=SELECTOR")]
    pub selects: Vec<String>,

    /// The `--select` values, parsed once by [`Args::parse_and_validate`].
    #[arg(skip)]
    pub named: Vec<NamedSelector>,

    /// Output format.
    #[arg(short = 'o', long, value_enum, default_value_t = OutputFormat::Text)]
    pub output: OutputFormat,

    /// Extract attribute value instead of text content.
    #[arg(short = 'a', long = "attribute", value_name = "ATTR")]
    pub attribute: Option<String>,

    /// Return only the first match.
    #[arg(short = '1', long)]
    pub first: bool,

    /// Colorize output.
    #[arg(short = 'c', long, value_enum, default_value_t = ColorMode::Auto)]
    pub color: ColorMode,

    /// Pretty-print JSON output.
    #[arg(short = 'p', long)]
    pub pretty: bool,

    /// Use NUL as line delimiter (for xargs -0).
    #[arg(short = '0', long)]
    pub null: bool,

    /// Suppress error messages.
    #[arg(short = 'q', long)]
    pub quiet: bool,

    /// Number of parallel threads for batch processing.
    #[arg(short = 'j', long, value_name = "N")]
    pub parallel: Option<usize>,

    /// Include filename prefix in output for multiple files.
    #[arg(short = 'H', long = "with-filename")]
    pub with_filename: bool,

    /// Suppress filename prefix in output.
    #[arg(long = "no-filename", conflicts_with = "with_filename")]
    pub no_filename: bool,

    /// Fetch HTML from URL instead of file.
    #[cfg(feature = "url")]
    #[arg(short = 'u', long = "url", value_name = "URL", conflicts_with = "files")]
    pub url: Option<String>,

    /// Start interactive REPL mode, with the given file or URL already loaded.
    #[arg(
        short = 'i',
        long = "interactive",
        conflicts_with_all = [
            "selects", "output", "attribute", "first", "pretty", "null", "parallel",
            "with_filename", "no_filename", "explain",
        ]
    )]
    pub interactive: bool,

    /// Explain selector (show specificity and hints).
    #[arg(long = "explain")]
    pub explain: bool,

    /// Request timeout in seconds (for URL fetch), at most 86400.
    #[cfg(feature = "url")]
    #[arg(
        long = "timeout",
        default_value = "30",
        value_name = "SECONDS",
        value_parser = clap::value_parser!(u64).range(..=MAX_TIMEOUT_SECS)
    )]
    pub timeout: u64,
}

/// Output format for extraction results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    /// Plain text (one result per line)
    Text,
    /// JSON array or object
    Json,
    /// HTML fragments
    Html,
    /// CSV format (for named selectors)
    Csv,
}

/// Color mode for terminal output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorMode {
    /// Auto-detect based on terminal
    Auto,
    /// Always colorize
    Always,
    /// Never colorize
    Never,
}

/// One `--select NAME=SELECTOR` option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSelector {
    /// Name the results are reported under.
    pub name: String,
    /// CSS selector, not yet compiled.
    pub selector: String,
}

/// Splits every value at its first `=` and keeps the order of the command line.
fn parse_named(selects: &[String]) -> Result<Vec<NamedSelector>, String> {
    let mut seen = HashSet::new();
    selects
        .iter()
        .map(|select| {
            let (name, selector) = select
                .split_once('=')
                .ok_or_else(|| format!("Invalid --select format: {select}. Use NAME=SELECTOR"))?;
            if !seen.insert(name) {
                return Err(format!("Duplicate --select name: {name}"));
            }
            Ok(NamedSelector { name: name.to_string(), selector: selector.to_string() })
        })
        .collect()
}

impl Args {
    /// Parse and validate arguments.
    ///
    /// # Errors
    ///
    /// Returns an error if arguments are invalid or conflicting.
    pub fn parse_and_validate() -> Result<Self, String> {
        let mut args = Self::parse();

        // clap fills SELECTOR first, but with --select or --interactive it is the first input file.
        if (args.interactive || !args.selects.is_empty())
            && let Some(first) = args.selector.take()
        {
            args.files.insert(0, first.into());
        }

        // clap cannot see a conflict for the input that was parsed as a selector.
        #[cfg(feature = "url")]
        if args.url.is_some() && !args.files.is_empty() {
            return Err("--url cannot be used with FILES".into());
        }

        if args.interactive && args.files.len() > 1 {
            return Err("--interactive loads at most one file".into());
        }

        // Interactive and explain modes don't need selectors
        if args.interactive || args.explain {
            return Ok(args);
        }

        if args.selector.is_none() && args.selects.is_empty() {
            return Err("Either <SELECTOR> or --select must be provided".into());
        }

        if args.output == OutputFormat::Csv && args.selects.is_empty() {
            return Err("CSV output requires --select for column names".into());
        }

        args.named = parse_named(&args.selects)?;

        if args.output == OutputFormat::Csv
            && !args.files.is_empty()
            && args.show_filename()
            && args.named.iter().any(|named| named.name == "file")
        {
            return Err("CSV output uses the column `file` for the file name; rename that \
                        --select or pass --no-filename"
                .into());
        }

        Ok(args)
    }

    /// Determine if filenames should be shown.
    #[must_use]
    pub fn show_filename(&self) -> bool {
        self.with_filename || (!self.no_filename && self.files.len() > 1)
    }

    /// The byte that ends each record of text and HTML output.
    #[must_use]
    pub const fn delimiter(&self) -> u8 {
        if self.null { b'\0' } else { b'\n' }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_named_splits_at_the_first_equals_in_order() {
        let parsed = parse_named(&["b=a[href=x]".into(), "a=h1".into()]).unwrap();

        let pairs: Vec<_> = parsed.iter().map(|n| (n.name.as_str(), n.selector.as_str())).collect();
        assert_eq!(pairs, [("b", "a[href=x]"), ("a", "h1")]);
    }

    #[test]
    fn test_parse_named_rejects_a_missing_equals_and_a_repeated_name() {
        assert_eq!(
            parse_named(&["foo".into()]).unwrap_err(),
            "Invalid --select format: foo. Use NAME=SELECTOR"
        );
        assert_eq!(
            parse_named(&["x=h1".into(), "x=a".into()]).unwrap_err(),
            "Duplicate --select name: x"
        );
    }

    #[test]
    fn test_show_filename_explicit() {
        let mut args = Args {
            selector: Some("h1".into()),
            files: vec![],
            selects: vec![],
            named: vec![],
            output: OutputFormat::Text,
            attribute: None,
            first: false,
            color: ColorMode::Auto,
            pretty: false,
            null: false,
            quiet: false,
            parallel: None,
            with_filename: true,
            no_filename: false,
            #[cfg(feature = "url")]
            url: None,
            interactive: false,
            explain: false,
            #[cfg(feature = "url")]
            timeout: 30,
        };

        assert!(args.show_filename());

        args.with_filename = false;
        args.no_filename = true;
        assert!(!args.show_filename());
    }

    #[test]
    fn test_show_filename_auto() {
        let mut args = Args {
            selector: Some("h1".into()),
            files: vec!["a.html".into()],
            selects: vec![],
            named: vec![],
            output: OutputFormat::Text,
            attribute: None,
            first: false,
            color: ColorMode::Auto,
            pretty: false,
            null: false,
            quiet: false,
            parallel: None,
            with_filename: false,
            no_filename: false,
            #[cfg(feature = "url")]
            url: None,
            interactive: false,
            explain: false,
            #[cfg(feature = "url")]
            timeout: 30,
        };

        assert!(!args.show_filename());

        args.files.push("b.html".into());
        assert!(args.show_filename());
    }
}
