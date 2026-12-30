//! scrape - High-performance HTML extraction CLI.

#![forbid(unsafe_code)]

mod args;
mod batch;
mod document;
mod extract;
mod failure;
#[cfg(feature = "url")]
mod fetch;
mod input;
mod job;
mod output;
mod records;
mod repl;
mod stream;
mod terminal;
#[cfg(feature = "url")]
mod urls;

#[cfg(feature = "url")]
use std::time::Duration;
use std::{
    fs::{self, File},
    io::{self, BufWriter, IsTerminal, Read, Write},
    ops::ControlFlow,
    path::Path,
    process::ExitCode,
};

use args::{Args, ArgsError, ColorMode, ErrorFormat, OutputFormat, RecordRequest};
// Only the integration tests use it; without this a `--lib --bins` test build reports it as
// unused.
#[cfg(test)]
use assert_cmd as _;
use batch::BatchError;
use document::{Parsed, Reading};
use extract::{Capture, Extractor, Query, Results, Source};
use failure::Failure;
use input::Decoding;
use job::{Elements, Job};
use output::{
    CsvOutput, HtmlOutput, JsonOutput, Output, OutputContext, PipeWriter, TextOutput, format_within,
};
use records::{RecordQuery, Records};
use scrape_core::{CompiledSelector, EncodingReport, Soup, query::explain};
use stream::{Stream, StreamError, Streamed};
use terminal::{Controls, Notation, TerminalWriter, report};
use tracing_subscriber::{EnvFilter, filter::LevelFilter};

fn main() -> ExitCode {
    init_tracing();

    let mut args = Args::parse_or_exit();
    let records = match args.validate() {
        Ok(records) => records,
        Err(e) => {
            let code = match e {
                ArgsError::Conflict(_) => 2,
                ArgsError::Invalid(_) => 4,
            };
            Failure::Usage(e.to_string()).print(args.error_format, None);
            return ExitCode::from(code);
        }
    };

    let reporter = Reporter { format: args.error_format, quiet: args.quiet };
    match run(&args, records.as_ref(), reporter) {
        Ok(status) => status.into(),
        Err(failure) => {
            reporter.report(&failure, None);
            Status::Failed.into()
        }
    }
}

/// How failures of a run are told, as `--error-format` and `--quiet` say.
#[derive(Debug, Clone, Copy)]
struct Reporter {
    format: ErrorFormat,
    quiet: bool,
}

impl Reporter {
    /// Reports a failure of the run, or of the input `file`.
    fn report(self, failure: &Failure, file: Option<&str>) {
        if !self.quiet {
            failure.print(self.format, file);
        }
    }
}

/// How a run ended, as reported by the exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    /// Something matched and every input was queried.
    Matched,
    /// Every input was queried and nothing matched.
    NoMatch,
    /// An input could not be read, parsed or queried.
    Failed,
}

impl Status {
    const fn of_matches(found: bool) -> Self {
        if found { Self::Matched } else { Self::NoMatch }
    }
}

impl From<Status> for ExitCode {
    fn from(status: Status) -> Self {
        match status {
            Status::Matched => Self::SUCCESS,
            Status::NoMatch => Self::from(1),
            Status::Failed => Self::from(2),
        }
    }
}

impl From<BatchError> for Failure {
    fn from(error: BatchError) -> Self {
        match error {
            BatchError::Emit(e) => Self::Output(e),
            other => Self::Usage(other.to_string()),
        }
    }
}

/// Logs to stderr as directed by `RUST_LOG`; silent without it.
fn init_tracing() {
    let filter =
        EnvFilter::builder().with_default_directive(LevelFilter::OFF.into()).from_env_lossy();
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .finish();
    // Not `init()`: that also forwards `log` records, and those of ureq can carry the request URL.
    if let Err(e) = tracing::subscriber::set_global_default(subscriber) {
        report(format_args!("Warning: logging is disabled: {e}"));
    }
}

fn run(
    args: &Args,
    records: Option<&RecordRequest>,
    reporter: Reporter,
) -> Result<Status, Failure> {
    if args.interactive {
        return run_repl(args);
    }

    // Stdout alone is line buffered: one write call for every match.
    let mut writer = BufWriter::new(PipeWriter::new(io::stdout().lock()));
    let controls = Controls::of(&io::stdout());

    let status = if args.explain {
        let mut shown = TerminalWriter::new(&mut writer, controls, Notation::Text);
        run_explain(args.selector.as_deref(), &mut shown)?
    } else if args.stream {
        run_stream(args, reporter, controls, &mut writer)?
    } else if let Some(RecordRequest { each, first, rest, format }) = records {
        let query = RecordQuery::compile(each, first, rest)?;
        let job = Records {
            query: &query,
            format: *format,
            limit: args.match_limit(),
            style: args.text_style(),
        };
        run_job(args, reporter, &job, controls, &mut writer)?
    } else {
        let query = match args.selector {
            Some(ref selector) => Query::single(selector)?,
            None => Query::named(&args.named)?,
        };
        let extractor = Extractor {
            query,
            source: args
                .attribute
                .as_deref()
                .map_or_else(|| Source::Text(args.text_style()), Source::Attribute),
            limit: args.match_limit(),
            capture: capture(args),
        };
        let job = Elements { extractor, output: make_output(args) };
        run_job(args, reporter, &job, controls, &mut writer)?
    };

    writer.flush().map_err(Failure::Output)?;
    Ok(status)
}

/// What the output format takes from each matched element.
fn capture(args: &Args) -> Capture {
    match args.output {
        OutputFormat::Text | OutputFormat::Csv => Capture::Value,
        OutputFormat::Json => Capture::Element(args.json_keys()),
        OutputFormat::Html => Capture::Fragment,
    }
}

/// How every input of the run is read. Invalid selectors are refused before any of them is.
fn reading(args: &Args) -> Result<Reading, Failure> {
    let exclude = args
        .exclude
        .as_deref()
        .map(|selector| {
            CompiledSelector::compile(selector).map_err(|e| {
                let context = format_args!("Invalid CSS selector '{selector}' for --exclude");
                Failure::invalid_selector(selector, context, &e)
            })
        })
        .transpose()?;
    Ok(Reading {
        exclude,
        #[cfg(feature = "url")]
        absolute: args
            .absolute_urls
            .then(|| urls::AbsoluteUrls { base_url: args.base.clone(), markup: args.markup() }),
    })
}

fn run_job<J: Job>(
    args: &Args,
    reporter: Reporter,
    job: &J,
    controls: Controls,
    writer: &mut dyn Write,
) -> Result<Status, Failure> {
    let reading = reading(args)?;
    if args.files.is_empty() {
        run_single(args, &reading, job, controls, writer)
    } else {
        run_files(args, reporter, &reading, job, controls, writer)
    }
}

fn run_repl(args: &Args) -> Result<Status, Failure> {
    let repl = repl::Repl::new().with_markup(args.markup());
    #[cfg(feature = "url")]
    let repl = repl.with_fetch_config(fetch_config(args));
    let mut repl = repl;

    if let Some(soup) = initial_document(args)? {
        repl.set_document(soup);
    }

    let mut stdout = TerminalWriter::new(io::stdout(), Controls::of(&io::stdout()), Notation::Text);
    if io::stdin().is_terminal() && io::stdout().is_terminal() {
        repl.run_terminal(&mut stdout).map_err(Failure::input)?;
        return Ok(Status::Matched);
    }

    // The session ends with its reader, rather than going on to read commands nobody sees.
    match repl.run(io::stdin().lock(), &mut stdout) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(Failure::Output(e)),
        _ => Ok(Status::Matched),
    }
}

/// The document given by `--url` or as a file, for a session to start with.
fn initial_document(args: &Args) -> Result<Option<Soup>, Failure> {
    #[cfg(feature = "url")]
    if let Some(ref url) = args.url {
        return Ok(Some(fetch_document(args, url)?.0));
    }

    args.files
        .first()
        .map(|path| {
            let text = fs::read_to_string(path).map_err(|e| {
                Failure::input(anyhow::Error::from(e).context(path.display().to_string()))
            })?;
            args.markup().parse(&text).map_err(Failure::parse)
        })
        .transpose()
}

fn run_explain(selector: Option<&str>, writer: &mut dyn Write) -> Result<Status, Failure> {
    let selector =
        selector.ok_or_else(|| Failure::Usage("--explain requires a selector".into()))?;
    let explanation =
        explain(selector).map_err(|e| Failure::selector(selector, e.to_string(), e.column()))?;
    writeln!(writer, "{}", explanation.format()).map_err(Failure::Output)?;
    Ok(Status::Matched)
}

fn make_output(args: &Args) -> Box<dyn Output> {
    let use_color = match args.color {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => io::stdout().is_terminal(),
    };
    match args.output {
        OutputFormat::Text => Box::new(TextOutput { color: use_color }),
        OutputFormat::Json => Box::new(JsonOutput { pretty: args.pretty }),
        OutputFormat::Html => Box::new(HtmlOutput),
        OutputFormat::Csv => Box::new(CsvOutput { formulas: args.formulas() }),
    }
}

/// Fetch limits as set on the command line.
#[cfg(feature = "url")]
fn fetch_config(args: &Args) -> fetch::FetchConfig {
    fetch::FetchConfig {
        timeout: Duration::from_secs(args.timeout),
        ..fetch::FetchConfig::default()
    }
}

/// The document at `url`, decoded as `--encoding` says, and the address it came from.
#[cfg(feature = "url")]
fn fetch_document(args: &Args, url: &str) -> Result<(Soup, String), Failure> {
    let page = fetch::fetch_url(url, &fetch_config(args)).map_err(|e| Failure::Fetch(e.into()))?;
    let label = args.encoding.as_ref().and_then(args::InputEncoding::label);
    Ok((args.markup().parse_page(&page, label)?, page.address.to_string()))
}

/// The document given by `--url`, or else read from stdin.
fn read_single(args: &Args, reading: &Reading) -> Result<Parsed, Failure> {
    #[cfg(feature = "url")]
    if let Some(ref url) = args.url {
        let (soup, address) = fetch_document(args, url)?;
        return Ok(reading.prepare(soup, Some(&address)));
    }

    let input = args.decoding().read(io::stdin().lock())?;
    if let Some(report) = input.encoding {
        input::log_encoding("<stdin>", report);
    }
    Ok(reading.prepare(input.soup, None))
}

fn run_single<J: Job>(
    args: &Args,
    reading: &Reading,
    job: &J,
    controls: Controls,
    writer: &mut dyn Write,
) -> Result<Status, Failure> {
    let found = job.query(read_single(args, reading)?);
    let context = OutputContext {
        filename: None,
        delimiter: args.delimiter(),
        first_document: true,
        controls,
    };
    job.write(writer, &found, &context).map_err(Failure::Output)?;
    Ok(Status::of_matches(job.found(&found)))
}

/// Streams stdin, or the files one after another, until the reader of the output is gone.
fn run_stream<W: Write>(
    args: &Args,
    reporter: Reporter,
    controls: Controls,
    writer: &mut BufWriter<PipeWriter<W>>,
) -> Result<Status, Failure> {
    let (Some(selector), Some(attribute)) = (args.selector.as_deref(), args.attribute.as_deref())
    else {
        return Err(Failure::Usage("--stream requires a selector and --attribute".into()));
    };
    let stream = Stream::new(selector, attribute)?;
    let output = make_output(args);

    let mut print = |input: &mut dyn Read, filename: Option<&str>| {
        let context =
            OutputContext { filename, delimiter: args.delimiter(), first_document: true, controls };
        stream.run(input, &mut |values| {
            output.format_single(writer, Results::Ready(values), &context)?;
            writer.flush()?;
            // Endless input would otherwise be read forever.
            Ok(if writer.get_ref().is_closed() {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            })
        })
    };

    if args.files.is_empty() {
        let streamed = print(&mut io::stdin().lock(), None);
        let found = match streamed {
            Ok(Streamed::Complete { found }) => found,
            Ok(Streamed::Stopped) => true,
            Err(StreamError::Output(e)) => return Err(Failure::Output(e)),
            Err(StreamError::Input(failure)) => return Err(failure),
        };
        return Ok(Status::of_matches(found));
    }

    let mut found = false;
    let mut failed = false;
    for path in &args.files {
        let filename = path.display().to_string();
        let result = File::open(path).map_err(|e| StreamError::Input(Failure::input(e))).and_then(
            |mut file| print(&mut file, args.show_filename().then_some(filename.as_str())),
        );
        match result {
            Ok(Streamed::Complete { found: matched }) => found |= matched,
            Ok(Streamed::Stopped) => {
                found = true;
                break;
            }
            Err(StreamError::Output(e)) => return Err(Failure::Output(e)),
            Err(StreamError::Input(failure)) => {
                failed = true;
                reporter.report(&failure, Some(&filename));
            }
        }
    }

    Ok(if failed { Status::Failed } else { Status::of_matches(found) })
}

/// Most output of one file that its worker holds ready. Larger output is formatted again while it
/// is written, since nested matches can make it many times the size of the file.
const HELD_OUTPUT: usize = 4 * 1024 * 1024;

/// What a worker hands over for one file.
struct Queried<F> {
    /// Whether the file yielded any value.
    found: bool,
    /// How the file was decoded, if its encoding was detected.
    encoding: Option<EncodingReport>,
    results: FileOutput<F>,
}

/// The results of one file on their way to the output.
enum FileOutput<F> {
    /// Formatted by the worker, without a header.
    Formatted(Vec<u8>),
    /// Too large to hold formatted.
    Unformatted(Box<F>),
}

/// Queries one file and formats what was found, so that the workers share that work too.
fn query_file<J: Job>(
    args: &Args,
    decoding: Decoding<'_>,
    reading: &Reading,
    job: &J,
    controls: Controls,
    path: &Path,
) -> Result<Queried<J::Found>, Failure> {
    let input = decoding.read_file(path)?;
    let matches = job.query(reading.prepare(input.soup, None));
    let filename = path.display().to_string();
    let context = OutputContext {
        filename: args.show_filename().then_some(filename.as_str()),
        delimiter: args.delimiter(),
        // Which file is the first to be written is not known here.
        first_document: false,
        controls,
    };
    let formatted = format_within(HELD_OUTPUT, |writer| job.write(writer, &matches, &context))
        .map_err(Failure::Output)?;
    Ok(Queried {
        found: job.found(&matches),
        encoding: input.encoding,
        results: formatted
            .map_or_else(|| FileOutput::Unformatted(Box::new(matches)), FileOutput::Formatted),
    })
}

fn run_files<J: Job>(
    args: &Args,
    reporter: Reporter,
    reading: &Reading,
    job: &J,
    controls: Controls,
    writer: &mut dyn Write,
) -> Result<Status, Failure> {
    let mut found = false;
    let mut failed = false;
    let mut first_document = true;
    let decoding = args.decoding();

    batch::process_files(
        &args.files,
        args.parallel,
        |path| query_file(args, decoding, reading, job, controls, path),
        |file| {
            match file.result {
                Ok(queried) => {
                    // Logged here so that the lines follow the order of the files.
                    if let Some(report) = queried.encoding {
                        input::log_encoding(&file.filename, report);
                    }
                    found |= queried.found;
                    // Empty results are formatted too: they are a JSON document and a CSV header.
                    let context = OutputContext {
                        filename: args.show_filename().then_some(file.filename.as_str()),
                        delimiter: args.delimiter(),
                        first_document,
                        controls,
                    };
                    match queried.results {
                        FileOutput::Formatted(bytes) => {
                            if first_document {
                                job.write_header(writer, &context)?;
                            }
                            writer.write_all(&bytes)?;
                        }
                        FileOutput::Unformatted(matches) => {
                            job.write(writer, &matches, &context)?;
                        }
                    }
                    first_document = false;
                }
                Err(failure) => {
                    failed = true;
                    if !reporter.quiet {
                        // Keeps the diagnostic after the results that precede it.
                        writer.flush()?;
                        reporter.report(&failure, Some(&file.filename));
                    }
                }
            }
            // The reader gets each file's results when it is done, not when the run is.
            writer.flush()
        },
    )?;

    Ok(if failed { Status::Failed } else { Status::of_matches(found) })
}
