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

#[cfg(feature = "url")]
use std::time::Duration;
use std::{
    fs::{self, File},
    io::{self, BufWriter, IsTerminal, Read, Write},
    ops::ControlFlow,
    process::ExitCode,
};

use anyhow::Context;
use args::{Args, ArgsError, ColorMode, OutputFormat};
// Only the integration tests use it; without this a `--lib --bins` test build reports it as
// unused.
#[cfg(test)]
use assert_cmd as _;
use extract::{Capture, Extractor, Matches, Query, Source};
use output::{CsvOutput, HtmlOutput, JsonOutput, Output, OutputContext, PipeWriter, TextOutput};
use scrape_core::{Soup, query::explain};
use stream::{Stream, StreamError, Streamed};
use tracing_subscriber::{EnvFilter, filter::LevelFilter};

fn main() -> ExitCode {
    init_tracing();

    let args = match Args::parse_and_validate() {
        Ok(args) => args,
        Err(e) => {
            eprintln!("Error: {e}");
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
                eprintln!("Error: {e:#}");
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
        eprintln!("Warning: logging is disabled: {e}");
    }
}

fn run(args: &Args) -> anyhow::Result<Status> {
    if args.interactive {
        return run_repl(args);
    }

    // Stdout alone is line buffered: one write call for every match.
    let mut writer = BufWriter::new(PipeWriter::new(io::stdout().lock()));

    let status = if args.explain {
        run_explain(args.selector.as_deref(), &mut writer)?
    } else if args.stream {
        run_stream(args, &mut writer)?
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
            run_single(args, &extractor, output.as_ref(), &mut writer)?
        } else {
            run_files(args, &extractor, output.as_ref(), &mut writer)?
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

    if io::stdin().is_terminal() && io::stdout().is_terminal() {
        repl.run_terminal(&mut io::stdout())?;
        return Ok(Status::Matched);
    }

    // The session ends with its reader, rather than going on to read commands nobody sees.
    match repl.run(io::stdin().lock(), &mut io::stdout()) {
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
        return Ok(extractor.query_document(&fetch_document(args, url)?));
    }

    let extracted = args.decoding().extract_reader(extractor, io::stdin().lock())?;
    extracted.log_encoding("<stdin>");
    Ok(extracted.matches)
}

fn run_single(
    args: &Args,
    extractor: &Extractor<'_>,
    output: &dyn Output,
    writer: &mut dyn Write,
) -> anyhow::Result<Status> {
    let matches = extract_single(args, extractor)?;
    let context =
        OutputContext { filename: None, delimiter: args.delimiter(), first_document: true };
    output.format(writer, &matches, &context)?;
    Ok(Status::of_matches(matches.has_value()))
}

/// Streams stdin, or the files one after another, until the reader of the output is gone.
fn run_stream<W: Write>(
    args: &Args,
    writer: &mut BufWriter<PipeWriter<W>>,
) -> anyhow::Result<Status> {
    let selector = args.selector.as_deref().context("--stream requires a selector")?;
    let attribute = args.attribute.as_deref().context("--stream requires --attribute")?;
    let stream = Stream::new(selector, attribute)?;
    let output = make_output(args);

    let mut print = |input: &mut dyn Read, filename: Option<&str>| {
        let context = OutputContext { filename, delimiter: args.delimiter(), first_document: true };
        stream.run(input, &mut |values| {
            output.format_single(writer, values, &context)?;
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
                    eprintln!("{filename}: {e:#}");
                }
            }
        }
    }

    Ok(if failed { Status::Failed } else { Status::of_matches(found) })
}

fn run_files(
    args: &Args,
    extractor: &Extractor<'_>,
    output: &dyn Output,
    writer: &mut dyn Write,
) -> anyhow::Result<Status> {
    let mut found = false;
    let mut failed = false;
    let mut first_document = true;
    let decoding = args.decoding();

    batch::process_files(
        &args.files,
        args.parallel,
        |path| decoding.extract_file(extractor, path),
        |file| {
            match file.result {
                Ok(extracted) => {
                    // Logged here so that the lines follow the order of the files.
                    extracted.log_encoding(&file.filename);
                    let matches = extracted.matches;
                    found |= matches.has_value();
                    // Empty results are formatted too: they are a JSON document and a CSV header.
                    let context = OutputContext {
                        filename: args.show_filename().then_some(file.filename.as_str()),
                        delimiter: args.delimiter(),
                        first_document,
                    };
                    output.format(writer, &matches, &context)?;
                    first_document = false;
                }
                Err(e) => {
                    failed = true;
                    if !args.quiet {
                        // Keeps the diagnostic after the results that precede it.
                        writer.flush()?;
                        eprintln!("{}: {e}", file.filename);
                    }
                }
            }
            // The reader gets each file's results when it is done, not when the run is.
            writer.flush()
        },
    )?;

    Ok(if failed { Status::Failed } else { Status::of_matches(found) })
}
