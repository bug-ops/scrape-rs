//! scrape - High-performance HTML extraction CLI.

#![forbid(unsafe_code)]

mod args;
mod batch;
mod extract;
#[cfg(feature = "url")]
mod fetch;
mod input;
mod output;
mod repl;
mod stream;
mod terminal;

#[cfg(feature = "url")]
use std::time::Duration;
use std::{
    fs::{self, File},
    io::{self, BufWriter, IsTerminal, Read, Write},
    ops::ControlFlow,
    path::Path,
    process::ExitCode,
};

use anyhow::Context;
use args::{Args, ArgsError, ColorMode, OutputFormat};
// Only the integration tests use it; without this a `--lib --bins` test build reports it as
// unused.
#[cfg(test)]
use assert_cmd as _;
use extract::{Capture, Extractor, Matches, Query, Results, Source};
use input::{Decoding, Extracted};
use output::{
    CsvOutput, HtmlOutput, JsonOutput, Output, OutputContext, PipeWriter, TextOutput, format_within,
};
use scrape_core::{EncodingReport, Soup, query::explain};
use stream::{Stream, StreamError, Streamed};
use terminal::{Controls, Notation, TerminalWriter, report};
use tracing_subscriber::{EnvFilter, filter::LevelFilter};

fn main() -> ExitCode {
    init_tracing();

    let args = match Args::parse_and_validate() {
        Ok(args) => args,
        Err(e) => {
            report(format_args!("Error: {e}"));
            return ExitCode::from(match e {
                ArgsError::Conflict(_) => 2,
                ArgsError::Invalid(_) => 4,
            });
        }
    };

    match run(&args) {
        Ok(status) => status.into(),
        Err(e) => {
            if !args.quiet {
                report(format_args!("Error: {e:#}"));
            }
            Status::Failed.into()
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

fn run(args: &Args) -> anyhow::Result<Status> {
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
        run_stream(args, controls, &mut writer)?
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
                .map_or_else(|| Source::Text(args.text_options()), Source::Attribute),
            first_only: args.first,
            capture: Capture::from(args.output),
        };
        let output = make_output(args);

        if args.files.is_empty() {
            run_single(args, &extractor, output.as_ref(), controls, &mut writer)?
        } else {
            run_files(args, &extractor, output.as_ref(), controls, &mut writer)?
        }
    };

    writer.flush()?;
    Ok(status)
}

fn run_repl(args: &Args) -> anyhow::Result<Status> {
    let repl = repl::Repl::new().with_markup(args.markup());
    #[cfg(feature = "url")]
    let repl = repl.with_fetch_config(fetch_config(args));
    let mut repl = repl;

    if let Some(soup) = initial_document(args)? {
        repl.set_document(soup);
    }

    let mut stdout = TerminalWriter::new(io::stdout(), Controls::of(&io::stdout()), Notation::Text);
    if io::stdin().is_terminal() && io::stdout().is_terminal() {
        repl.run_terminal(&mut stdout)?;
        return Ok(Status::Matched);
    }

    // The session ends with its reader, rather than going on to read commands nobody sees.
    match repl.run(io::stdin().lock(), &mut stdout) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(e.into()),
        _ => Ok(Status::Matched),
    }
}

/// The document given by `--url` or as a file, for a session to start with.
fn initial_document(args: &Args) -> anyhow::Result<Option<Soup>> {
    #[cfg(feature = "url")]
    if let Some(ref url) = args.url {
        return Ok(Some(fetch_document(args, url)?));
    }

    args.files
        .first()
        .map(|path| {
            let text = fs::read_to_string(path).with_context(|| path.display().to_string())?;
            Ok(args.markup().parse(&text)?)
        })
        .transpose()
}

fn run_explain(selector: Option<&str>, writer: &mut dyn Write) -> anyhow::Result<Status> {
    let selector = selector.context("--explain requires a selector")?;
    let explanation = explain(selector)?;
    writeln!(writer, "{}", explanation.format())?;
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
        OutputFormat::Csv => Box::new(CsvOutput),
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

/// The document at `url`, decoded as `--encoding` says.
#[cfg(feature = "url")]
fn fetch_document(args: &Args, url: &str) -> anyhow::Result<Soup> {
    let page = fetch::fetch_url(url, &fetch_config(args))?;
    let label = args.encoding.as_ref().and_then(args::InputEncoding::label);
    Ok(args.markup().parse_page(&page, label)?)
}

/// What the query finds in the document given by `--url`, or else read from stdin.
fn extract_single(args: &Args, extractor: &Extractor<'_>) -> anyhow::Result<Matches> {
    #[cfg(feature = "url")]
    if let Some(ref url) = args.url {
        return Ok(extractor.query_document(fetch_document(args, url)?));
    }

    let extracted = args.decoding().extract_reader(extractor, io::stdin().lock())?;
    extracted.log_encoding("<stdin>");
    Ok(extracted.matches)
}

fn run_single(
    args: &Args,
    extractor: &Extractor<'_>,
    output: &dyn Output,
    controls: Controls,
    writer: &mut dyn Write,
) -> anyhow::Result<Status> {
    let matches = extract_single(args, extractor)?;
    let context = OutputContext {
        filename: None,
        delimiter: args.delimiter(),
        first_document: true,
        controls,
    };
    output.format(writer, extractor, &matches, &context)?;
    Ok(Status::of_matches(extractor.has_value(&matches)))
}

/// Streams stdin, or the files one after another, until the reader of the output is gone.
fn run_stream<W: Write>(
    args: &Args,
    controls: Controls,
    writer: &mut BufWriter<PipeWriter<W>>,
) -> anyhow::Result<Status> {
    let selector = args.selector.as_deref().context("--stream requires a selector")?;
    let attribute = args.attribute.as_deref().context("--stream requires --attribute")?;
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
        let found = match streamed? {
            Streamed::Complete { found } => found,
            Streamed::Stopped => true,
        };
        return Ok(Status::of_matches(found));
    }

    let mut found = false;
    let mut failed = false;
    for path in &args.files {
        let filename = path.display().to_string();
        let result =
            File::open(path).map_err(|e| StreamError::Input(e.into())).and_then(|mut file| {
                print(&mut file, args.show_filename().then_some(filename.as_str()))
            });
        match result {
            Ok(Streamed::Complete { found: matched }) => found |= matched,
            Ok(Streamed::Stopped) => {
                found = true;
                break;
            }
            Err(StreamError::Output(e)) => return Err(e.into()),
            Err(StreamError::Input(e)) => {
                failed = true;
                if !args.quiet {
                    report(format_args!("{filename}: {e:#}"));
                }
            }
        }
    }

    Ok(if failed { Status::Failed } else { Status::of_matches(found) })
}

/// Most output of one file that its worker holds ready. Larger output is formatted again while it
/// is written, since nested matches can make it many times the size of the file.
const HELD_OUTPUT: usize = 4 * 1024 * 1024;

/// What a worker hands over for one file.
struct Queried {
    /// Whether the file yielded any value.
    found: bool,
    /// How the file was decoded, if its encoding was detected.
    encoding: Option<EncodingReport>,
    results: FileOutput,
}

/// The results of one file on their way to the output.
enum FileOutput {
    /// Formatted by the worker, without a header.
    Formatted(Vec<u8>),
    /// Too large to hold formatted.
    Unformatted(Box<Matches>),
}

/// Queries one file and formats what was found, so that the workers share that work too.
fn query_file(
    args: &Args,
    decoding: Decoding<'_>,
    extractor: &Extractor<'_>,
    output: &dyn Output,
    controls: Controls,
    path: &Path,
) -> anyhow::Result<Queried> {
    let Extracted { matches, encoding } = decoding.extract_file(extractor, path)?;
    let filename = path.display().to_string();
    let context = OutputContext {
        filename: args.show_filename().then_some(filename.as_str()),
        delimiter: args.delimiter(),
        // Which file is the first to be written is not known here.
        first_document: false,
        controls,
    };
    let formatted =
        format_within(HELD_OUTPUT, |writer| output.format(writer, extractor, &matches, &context))?;
    Ok(Queried {
        found: extractor.has_value(&matches),
        encoding,
        results: formatted
            .map_or_else(|| FileOutput::Unformatted(Box::new(matches)), FileOutput::Formatted),
    })
}

fn run_files(
    args: &Args,
    extractor: &Extractor<'_>,
    output: &dyn Output,
    controls: Controls,
    writer: &mut dyn Write,
) -> anyhow::Result<Status> {
    let mut found = false;
    let mut failed = false;
    let mut first_document = true;
    let decoding = args.decoding();

    batch::process_files(
        &args.files,
        args.parallel,
        |path| query_file(args, decoding, extractor, output, controls, path),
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
                                let columns = extractor.query.column_names();
                                output.write_header(writer, &columns, &context)?;
                            }
                            writer.write_all(&bytes)?;
                        }
                        FileOutput::Unformatted(matches) => {
                            output.format(writer, extractor, &matches, &context)?;
                        }
                    }
                    first_document = false;
                }
                Err(e) => {
                    failed = true;
                    if !args.quiet {
                        // Keeps the diagnostic after the results that precede it.
                        writer.flush()?;
                        report(format_args!("{}: {e}", file.filename));
                    }
                }
            }
            // The reader gets each file's results when it is done, not when the run is.
            writer.flush()
        },
    )?;

    Ok(if failed { Status::Failed } else { Status::of_matches(found) })
}
