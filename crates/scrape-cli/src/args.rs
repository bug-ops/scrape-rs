//! CLI argument parsing using clap derive.

use std::{collections::HashSet, ffi::OsString, path::PathBuf};

use clap::{CommandFactory, Parser, ValueEnum, builder::Styles};
use scrape_core::{CompiledSelector, TextOptions};

use crate::{
    input::{Decoding, Markup, decode_options},
    terminal::report,
};

/// One day. Far larger values overflow the deadline arithmetic of the HTTP client.
#[cfg(feature = "url")]
const MAX_TIMEOUT_SECS: u64 = 86_400;

/// Most threads `--parallel` accepts; far more fail to start with an unhelpful OS error.
const MAX_THREADS: u64 = 1024;

/// Why parsed arguments cannot be run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ArgsError {
    /// Options that exclude each other where clap cannot say so; exits like clap's conflicts.
    #[error("{0}")]
    Conflict(&'static str),
    /// Any other combination of arguments that clap cannot reject.
    #[error("{0}")]
    Invalid(String),
}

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
    scrape --stream -a href 'a' page.html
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

    /// Put this between the pieces of text of a match, instead of nothing.
    #[arg(long, value_name = "S", conflicts_with_all = ["attribute", "interactive", "explain"])]
    pub separator: Option<String>,

    /// Trim whitespace around each piece of text and leave out the empty ones.
    #[arg(long, conflicts_with_all = ["attribute", "interactive", "explain"])]
    pub strip: bool,

    /// Decode the input in the encoding a browser would choose.
    ///
    /// With `auto`, a byte order mark or a `meta` declaration decides, else the input is read as
    /// UTF-8 if valid and as windows-1252 otherwise. A label, such as windows-1251, wins over
    /// `meta` and loses to a byte order mark; an unknown label is ignored. Without this option
    /// files and standard input have to be UTF-8.
    #[cfg_attr(
        feature = "url",
        doc = "A page fetched with --url is decoded this way without the option too, and a label",
        doc = "wins over its Content-Type charset."
    )]
    /// `RUST_LOG=scrape=debug` reports the encoding used.
    #[arg(long, value_name = "LABEL|auto", conflicts_with_all = ["interactive", "explain"])]
    pub encoding: Option<InputEncoding>,

    /// Read the inputs as XML. Files and standard input have to be UTF-8.
    #[cfg_attr(
        feature = "url",
        doc = "",
        doc = "A page fetched with --url is read by its byte order mark or Content-Type charset,",
        doc = "else as UTF-8; its XML declaration is not read."
    )]
    ///
    /// Names keep their case and selectors match them ignoring ASCII case. A prefix is part of
    /// the name and is written escaped, as in `media\:title`.
    #[arg(long, conflicts_with_all = ["encoding", "stream", "explain"])]
    pub xml: bool,

    /// Print an attribute of each matching tag while the input is read.
    ///
    /// No document is built: this matches tags as written in the source, not the parsed
    /// document. Needs --attribute and a selector without combinators or positional
    /// pseudo-classes. Files are read one after another.
    #[arg(
        long,
        requires = "attribute",
        conflicts_with_all = ["selects", "first", "encoding", "interactive", "explain"]
    )]
    pub stream: bool,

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

    /// Number of parallel threads for batch processing, at most 1024; 0 means one per core.
    #[arg(
        short = 'j',
        long,
        value_name = "N",
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(..=MAX_THREADS)
    )]
    pub parallel: Option<usize>,

    /// Include filename prefix in output for multiple files.
    #[arg(short = 'H', long = "with-filename")]
    pub with_filename: bool,

    /// Suppress filename prefix in output.
    #[arg(long = "no-filename", conflicts_with = "with_filename")]
    pub no_filename: bool,

    /// Fetch HTML from URL instead of file.
    #[cfg(feature = "url")]
    #[arg(
        short = 'u',
        long = "url",
        value_name = "URL",
        conflicts_with_all = ["files", "stream"]
    )]
    pub url: Option<String>,

    /// Start interactive REPL mode, with the given file
    #[cfg_attr(feature = "url", doc = "or URL")]
    /// already loaded.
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

/// The value of `--encoding`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputEncoding {
    /// Chosen from the input alone.
    Auto,
    /// A label of the WHATWG Encoding Standard, as a transport would declare it.
    Label(String),
}

impl InputEncoding {
    /// The label, if one was given rather than `auto`.
    pub fn label(&self) -> Option<&str> {
        match self {
            Self::Auto => None,
            Self::Label(label) => Some(label),
        }
    }
}

impl From<String> for InputEncoding {
    fn from(value: String) -> Self {
        if value == "auto" { Self::Auto } else { Self::Label(value) }
    }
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

/// Ends the run for a command line clap rejects, and for `--help` and `--version`.
fn exit_with(error: &clap::Error) -> ! {
    if !error.use_stderr() {
        error.exit();
    }
    report(usage_message(std::env::args_os(), error).trim_end());
    std::process::exit(error.exit_code())
}

/// The text of a usage error with the arguments as they were given, for `report` to escape.
///
/// clap's plain text drops escape sequences along with its own colour codes, so the command line is
/// parsed once more without styles.
fn usage_message<I, T>(argv: I, error: &clap::Error) -> String
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    Args::command()
        .styles(Styles::plain())
        .try_get_matches_from(argv)
        .map_or_else(|plain| plain.render().ansi().to_string(), |_| error.render().to_string())
}

impl Args {
    /// Parse and validate arguments.
    ///
    /// # Errors
    ///
    /// Returns an [`ArgsError`] if arguments are invalid or conflicting.
    pub fn parse_and_validate() -> Result<Self, ArgsError> {
        let mut args = Self::try_parse().unwrap_or_else(|error| exit_with(&error));

        // clap fills SELECTOR first, but with --select or --interactive it is the first input file.
        if (args.interactive || !args.selects.is_empty())
            && let Some(first) = args.selector.take()
        {
            args.files.insert(0, first.into());
        }

        // clap cannot see a conflict for the input that was parsed as a selector.
        #[cfg(feature = "url")]
        if args.url.is_some() && !args.files.is_empty() {
            return Err(ArgsError::Conflict("--url cannot be used with FILES"));
        }

        if args.interactive && args.files.len() > 1 {
            return Err(ArgsError::Invalid("--interactive loads at most one file".into()));
        }

        // clap cannot express a conflict with one value of an option.
        if (args.strip || args.separator.is_some()) && args.output == OutputFormat::Html {
            return Err(ArgsError::Conflict("--separator and --strip cannot be used with -o html"));
        }
        if args.stream && args.output != OutputFormat::Text {
            return Err(ArgsError::Conflict("--stream prints plain text only"));
        }

        // Interactive and explain modes don't need selectors
        if args.interactive || args.explain {
            return Ok(args);
        }

        if args.selector.is_none() && args.selects.is_empty() {
            return Err(ArgsError::Invalid(
                "Either <SELECTOR> or --select must be provided".into(),
            ));
        }

        if args.output == OutputFormat::Csv && args.selects.is_empty() {
            return Err(ArgsError::Invalid("CSV output requires --select for column names".into()));
        }

        args.named = parse_named(&args.selects).map_err(ArgsError::Invalid)?;

        // An invalid selector is left to the run, which reports it like any other.
        if args.stream
            && let Some(selector) = &args.selector
            && CompiledSelector::compile(selector).is_ok_and(|s| s.depends_on_tree())
        {
            return Err(ArgsError::Invalid(format!(
                "--stream cannot use the selector '{selector}': combinators and pseudo-classes \
                 such as :first-child depend on the document tree, which --stream does not build"
            )));
        }

        if args.output == OutputFormat::Csv
            && !args.files.is_empty()
            && args.show_filename()
            && args.named.iter().any(|named| named.name == "file")
        {
            return Err(ArgsError::Invalid(
                "CSV output uses the column `file` for the file name; rename that --select or \
                 pass --no-filename"
                    .into(),
            ));
        }

        Ok(args)
    }

    /// Determine if filenames should be shown.
    #[must_use]
    pub fn show_filename(&self) -> bool {
        self.with_filename || (!self.no_filename && self.files.len() > 1)
    }

    /// How the text of a match is joined.
    #[must_use]
    pub fn text_options(&self) -> TextOptions<'_> {
        TextOptions::new()
            .separator(self.separator.as_deref().unwrap_or_default())
            .strip(self.strip)
    }

    /// The markup language of the inputs.
    #[must_use]
    pub const fn markup(&self) -> Markup {
        if self.xml { Markup::Xml } else { Markup::Html }
    }

    /// How files and stdin are turned into documents.
    #[must_use]
    pub fn decoding(&self) -> Decoding<'_> {
        self.encoding.as_ref().map_or_else(
            || Decoding::Utf8(self.markup()),
            |encoding| Decoding::Detect(decode_options(encoding.label())),
        )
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
    use crate::terminal::Controls;

    #[test]
    fn test_a_usage_error_shows_the_control_characters_of_arguments() {
        let argv = ["scrape", "--x\x1b]0;t\x07", "p"];
        let error = Args::try_parse_from(argv).unwrap_err();

        let message = usage_message(argv, &error);
        let shown = Controls::Escape.apply(&message);

        assert!(shown.contains("'--x\\x1b]0;t\\x07'"), "{shown:?}");
        assert!(!shown.contains("\\x1b["), "{shown:?}");
    }

    #[test]
    fn test_interactive_help_mentions_a_url_only_with_the_url_feature() {
        let command = Args::command();
        let help = command
            .get_arguments()
            .find(|arg| arg.get_id() == "interactive")
            .and_then(clap::Arg::get_help)
            .unwrap()
            .to_string();

        assert_eq!(help.contains("URL"), cfg!(feature = "url"), "{help}");
    }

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
        let mut args = Args::parse_from(["scrape", "-H", "h1"]);
        assert!(args.show_filename());

        args.with_filename = false;
        args.no_filename = true;
        assert!(!args.show_filename());
    }

    #[test]
    fn test_show_filename_auto() {
        let mut args = Args::parse_from(["scrape", "h1", "a.html"]);
        assert!(!args.show_filename());

        args.files.push("b.html".into());
        assert!(args.show_filename());
    }

    #[test]
    fn test_encoding_auto_is_not_a_label() {
        let parsed = |value| Args::parse_from(["scrape", "--encoding", value, "h1"]).encoding;

        assert_eq!(parsed("auto"), Some(InputEncoding::Auto));
        assert_eq!(parsed("koi8-r"), Some(InputEncoding::Label("koi8-r".into())));
    }
}
