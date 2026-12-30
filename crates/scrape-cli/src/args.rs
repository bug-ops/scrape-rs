//! CLI argument parsing using clap derive.

use std::{collections::HashSet, ffi::OsString, num::NonZeroUsize, path::PathBuf};

use clap::{CommandFactory, Parser, ValueEnum, builder::Styles};
use scrape_core::CompiledSelector;

use crate::{
    document::TextStyle,
    extract::JsonKeys,
    failure::Failure,
    input::{Decoding, Markup, decode_options},
    output::{Formulas, RecordFormat},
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
    scrape --each li -o csv -s name='a' -s url='a@href' page.html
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

    /// The `--select` values, parsed once by [`Args::validate`].
    #[arg(skip)]
    pub named: Vec<NamedSelector>,

    /// Print one record for each match, with the --select fields read inside it.
    ///
    /// A field NAME=SELECTOR takes the text of the first match below the record, and
    /// NAME=SELECTOR@ATTR an attribute of it. The selector :scope, or none before @ATTR, reads the
    /// record itself. A missing value is null in JSON and an empty cell in CSV. Ancestor parts of
    /// a field selector may match outside the record. Needs --select and -o json or -o csv.
    #[arg(
        long,
        value_name = "SELECTOR",
        conflicts_with_all = ["attribute", "stream", "interactive", "explain", "json_keys"]
    )]
    pub each: Option<String>,

    /// Return at most N matches per selector and input; with --each, N records per input.
    #[arg(long, value_name = "N", conflicts_with_all = ["first", "stream", "interactive", "explain"])]
    pub limit: Option<NonZeroUsize>,

    /// The keys of each match in JSON output: a comma separated list of attrs, html and text.
    ///
    /// Keys that are left out are not computed. Needs -o json.
    #[arg(
        long,
        value_name = "LIST",
        value_enum,
        value_delimiter = ',',
        conflicts_with_all = ["interactive", "explain"]
    )]
    pub json_keys: Vec<JsonKey>,

    /// Leave the text of matching descendants out of each match.
    ///
    /// The matched element itself is never left out, and markup is not changed.
    #[arg(
        long,
        value_name = "SELECTOR",
        conflicts_with_all = ["attribute", "stream", "interactive", "explain"]
    )]
    pub exclude: Option<String>,

    /// Print the URLs of attributes as absolute URLs.
    ///
    /// Resolves action, background, cite, data, formaction, href, longdesc, manifest, poster and
    /// src against the first base element, or else the address after redirects or --base-url.
    /// Without any of them a value stays as written, as do markup and srcset; a base longer than
    /// 8 KiB is not used. Needs an attribute to print.
    #[cfg(feature = "url")]
    #[arg(long, conflicts_with_all = ["stream", "interactive", "explain"])]
    pub absolute_urls: bool,

    /// The address relative URLs of files and stdin are resolved against.
    #[cfg(feature = "url")]
    #[arg(long, value_name = "URL", conflicts_with = "url")]
    pub base_url: Option<String>,

    /// The --base-url value, parsed once by [`Args::validate`].
    #[cfg(feature = "url")]
    #[arg(skip)]
    pub base: Option<url::Url>,

    /// How errors are printed on stderr; `json` prints one object per line.
    #[arg(long, value_name = "FORMAT", value_enum, default_value_t = ErrorFormat::Text)]
    pub error_format: ErrorFormat,

    /// Prefix ' to each CSV cell that a spreadsheet would evaluate as a formula.
    ///
    /// A cell starting with =, +, -, @ or their full-width forms, a tab or a line break, a
    /// negative number included, and such a sign after a `;` or a line break inside a cell, also
    /// behind quotes or spaces.
    /// Without this option page content can become a formula. Import the file as comma separated.
    /// Needs -o csv.
    #[arg(long, conflicts_with_all = ["interactive", "explain"])]
    pub escape_formulas: bool,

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

/// One key of a match in JSON output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum JsonKey {
    /// The attributes
    Attrs,
    /// The outer HTML
    Html,
    /// The text or attribute value
    Text,
}

/// The value of `--error-format`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ErrorFormat {
    /// A line for people
    Text,
    /// A JSON object with kind, message and, if known, file, column and hint
    Json,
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
    selects.iter().map(|select| parse_select(select, &mut seen)).collect()
}

/// [`parse_named`] for the fields of `--each`, of which there is at least one.
fn parse_fields(
    first: &str,
    rest: &[String],
) -> Result<(NamedSelector, Vec<NamedSelector>), String> {
    let mut seen = HashSet::new();
    let first = parse_select(first, &mut seen)?;
    let rest =
        rest.iter().map(|select| parse_select(select, &mut seen)).collect::<Result<_, _>>()?;
    Ok((first, rest))
}

fn parse_select<'a>(select: &'a str, seen: &mut HashSet<&'a str>) -> Result<NamedSelector, String> {
    let (name, selector) = select
        .split_once('=')
        .ok_or_else(|| format!("Invalid --select format: {select}. Use NAME=SELECTOR"))?;
    if !seen.insert(name) {
        return Err(format!("Duplicate --select name: {name}"));
    }
    Ok(NamedSelector { name: name.to_string(), selector: selector.to_string() })
}

/// What `--each` asks for, checked as a whole.
#[derive(Debug)]
pub struct RecordRequest {
    /// The selector of the record elements.
    pub each: String,
    /// The first `--select`.
    pub first: NamedSelector,
    /// The other `--select` values, in order.
    pub rest: Vec<NamedSelector>,
    /// How records are written.
    pub format: RecordFormat,
}

impl RecordRequest {
    fn fields(&self) -> impl Iterator<Item = &NamedSelector> {
        std::iter::once(&self.first).chain(&self.rest)
    }
}

/// Ends the run for a command line clap rejects, and for `--help` and `--version`.
fn exit_with(error: &clap::Error) -> ! {
    if !error.use_stderr() {
        error.exit();
    }
    let message = usage_message(std::env::args_os(), error);
    if requests_json(std::env::args_os()) {
        let message = message.trim_end();
        let message = message.trim_prefix("error: ").to_owned();
        Failure::Usage(message).print(ErrorFormat::Json, None);
    } else {
        report(message.trim_end());
    }
    std::process::exit(error.exit_code())
}

/// Whether a command line that clap rejects asks for errors as JSON.
fn requests_json(argv: impl IntoIterator<Item = OsString>) -> bool {
    let options: Vec<_> = argv.into_iter().skip(1).take_while(|arg| arg != "--").collect();
    options.iter().any(|arg| arg == "--error-format=json")
        || options.windows(2).any(|pair| pair[0] == "--error-format" && pair[1] == "json")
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
    /// Parses the command line, ending the run if clap rejects it.
    pub fn parse_or_exit() -> Self {
        Self::try_parse().unwrap_or_else(|error| exit_with(&error))
    }

    /// Checks what clap cannot. With `--each` returns what it asks for, else fills in
    /// [`named`](Self::named).
    ///
    /// # Errors
    ///
    /// Returns an [`ArgsError`] if arguments are invalid or conflicting.
    pub fn validate(&mut self) -> Result<Option<RecordRequest>, ArgsError> {
        // clap fills SELECTOR first, but with --select or --interactive it is the first input file.
        if (self.interactive || !self.selects.is_empty())
            && let Some(first) = self.selector.take()
        {
            self.files.insert(0, first.into());
        }

        // clap cannot see a conflict for the input that was parsed as a selector.
        #[cfg(feature = "url")]
        if self.url.is_some() && !self.files.is_empty() {
            return Err(ArgsError::Conflict("--url cannot be used with FILES"));
        }

        if self.interactive && self.files.len() > 1 {
            return Err(ArgsError::Invalid("--interactive loads at most one file".into()));
        }

        self.check_formats()?;

        // Interactive and explain modes don't need selectors
        if self.interactive || self.explain {
            return Ok(None);
        }

        let records = self.record_request()?;
        if records.is_none() {
            if self.selector.is_none() && self.selects.is_empty() {
                return Err(ArgsError::Invalid(
                    "Either <SELECTOR> or --select must be provided".into(),
                ));
            }
            if self.output == OutputFormat::Csv && self.selects.is_empty() {
                return Err(ArgsError::Invalid(
                    "CSV output requires --select for column names".into(),
                ));
            }
            self.named = parse_named(&self.selects).map_err(ArgsError::Invalid)?;
        }

        #[cfg(feature = "url")]
        if self.absolute_urls && !self.prints_attribute(records.as_ref()) {
            return Err(ArgsError::Conflict(
                "--absolute-urls needs an attribute to print: -a, an --each field with @ATTR, or \
                 -o json with the attrs key",
            ));
        }

        // An invalid selector is left to the run, which reports it like any other.
        if self.stream
            && let Some(selector) = &self.selector
            && CompiledSelector::compile(selector).is_ok_and(|s| s.depends_on_tree())
        {
            return Err(ArgsError::Invalid(format!(
                "--stream cannot use the selector '{selector}': combinators and pseudo-classes \
                 such as :first-child depend on the document tree, which --stream does not build"
            )));
        }

        if self.output == OutputFormat::Csv
            && !self.files.is_empty()
            && self.show_filename()
            && self.selected(records.as_ref()).any(|named| named.name == "file")
        {
            return Err(ArgsError::Invalid(
                "CSV output uses the column `file` for the file name; rename that --select or \
                 pass --no-filename"
                    .into(),
            ));
        }

        Ok(records)
    }

    fn record_request(&self) -> Result<Option<RecordRequest>, ArgsError> {
        let Some(each) = &self.each else { return Ok(None) };
        let Some((first, rest)) = self.selects.split_first() else {
            return Err(ArgsError::Invalid("--each needs at least one -s NAME=SELECTOR".into()));
        };
        let format = match self.output {
            OutputFormat::Json => RecordFormat::Json { pretty: self.pretty },
            OutputFormat::Csv => RecordFormat::Csv(self.formulas()),
            OutputFormat::Text | OutputFormat::Html => {
                return Err(ArgsError::Conflict("--each needs -o json or -o csv"));
            }
        };
        let (first, rest) = parse_fields(first, rest).map_err(ArgsError::Invalid)?;
        Ok(Some(RecordRequest { each: each.clone(), first, rest, format }))
    }

    /// The `--select` values of the run, wherever validation put them.
    fn selected<'a>(
        &'a self,
        records: Option<&'a RecordRequest>,
    ) -> impl Iterator<Item = &'a NamedSelector> {
        self.named.iter().chain(records.into_iter().flat_map(RecordRequest::fields))
    }

    /// What to do with CSV cells that start a formula.
    #[must_use]
    pub const fn formulas(&self) -> Formulas {
        if self.escape_formulas { Formulas::Escape } else { Formulas::Keep }
    }

    /// The conflicts with one value of an option, which clap cannot express.
    #[cfg_attr(
        not(feature = "url"),
        expect(clippy::needless_pass_by_ref_mut, reason = "only the `url` build parses a value")
    )]
    fn check_formats(&mut self) -> Result<(), ArgsError> {
        if (self.strip || self.separator.is_some()) && self.output == OutputFormat::Html {
            return Err(ArgsError::Conflict("--separator and --strip cannot be used with -o html"));
        }
        if self.exclude.is_some() && self.output == OutputFormat::Html {
            return Err(ArgsError::Conflict("--exclude cannot be used with -o html"));
        }
        if self.stream && self.output != OutputFormat::Text {
            return Err(ArgsError::Conflict("--stream prints plain text only"));
        }
        if !self.json_keys.is_empty() && self.output != OutputFormat::Json {
            return Err(ArgsError::Conflict("--json-keys needs -o json"));
        }
        if self.escape_formulas && self.output != OutputFormat::Csv {
            return Err(ArgsError::Conflict("--escape-formulas needs -o csv"));
        }
        #[cfg(feature = "url")]
        self.check_urls()?;
        Ok(())
    }

    #[cfg(feature = "url")]
    fn check_urls(&mut self) -> Result<(), ArgsError> {
        if self.absolute_urls && self.output == OutputFormat::Html {
            return Err(ArgsError::Conflict("--absolute-urls cannot be used with -o html"));
        }
        let Some(base) = &self.base_url else { return Ok(()) };
        if !self.absolute_urls {
            return Err(ArgsError::Conflict("--base-url needs --absolute-urls"));
        }
        // The value is not repeated: it may hold a password.
        let base = url::Url::parse(base).ok().filter(|url| !url.cannot_be_a_base()).ok_or(
            ArgsError::Conflict("--base-url needs an absolute URL, such as https://example.com/"),
        )?;
        self.base = Some(base);
        Ok(())
    }

    /// Whether any attribute value reaches the output.
    #[cfg(feature = "url")]
    fn prints_attribute(&self, records: Option<&RecordRequest>) -> bool {
        if records.is_some() {
            return self
                .selected(records)
                .any(|named| crate::records::split_field(&named.selector).1.is_some());
        }
        if self.output != OutputFormat::Json {
            return self.attribute.is_some();
        }
        // With -a the text key of JSON holds the attribute.
        let keys = self.json_keys();
        keys.attrs || keys.text && self.attribute.is_some()
    }

    /// Determine if filenames should be shown.
    #[must_use]
    pub fn show_filename(&self) -> bool {
        self.with_filename || (!self.no_filename && self.files.len() > 1)
    }

    /// How the text of a match is joined.
    #[must_use]
    pub fn text_style(&self) -> TextStyle<'_> {
        TextStyle { separator: self.separator.as_deref().unwrap_or_default(), strip: self.strip }
    }

    /// The keys JSON output reports.
    #[must_use]
    pub fn json_keys(&self) -> JsonKeys {
        if self.json_keys.is_empty() {
            return JsonKeys::ALL;
        }
        let has = |key| self.json_keys.contains(&key);
        JsonKeys { attrs: has(JsonKey::Attrs), html: has(JsonKey::Html), text: has(JsonKey::Text) }
    }

    /// Most matches of each selector, or records, per input.
    #[must_use]
    pub const fn match_limit(&self) -> Option<NonZeroUsize> {
        if self.first { Some(NonZeroUsize::MIN) } else { self.limit }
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
    fn test_json_errors_are_requested_only_before_the_end_of_options() {
        let requests = |args: &[&str]| requests_json(args.iter().map(OsString::from));

        assert!(requests(&["scrape", "--nope", "--error-format", "json"]));
        assert!(requests(&["scrape", "--error-format=json", "p"]));
        assert!(!requests(&["scrape", "--", "--error-format=json"]));
        assert!(!requests(&["scrape", "--error-format", "text", "json"]));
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
