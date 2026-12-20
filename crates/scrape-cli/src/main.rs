//! scrape - High-performance HTML extraction CLI.

mod args;
mod batch;
mod extract;
#[cfg(feature = "url")]
mod fetch;
mod output;
mod repl;

#[cfg(feature = "url")]
use std::time::Duration;
use std::{
    io::{self, Read, Write},
    process::ExitCode,
};

use anyhow::Context;
use args::{Args, ColorMode, OutputFormat};
use extract::{Capture, Extractor, Matches, Query};
use is_terminal::IsTerminal;
use output::{CsvOutput, HtmlOutput, JsonOutput, Output, PipeWriter, TextOutput};
use scrape_core::query::explain;
use tracing_subscriber::{EnvFilter, filter::LevelFilter};

fn main() -> ExitCode {
    init_tracing();

    let args = match Args::parse_and_validate() {
        Ok(args) => args,
        Err(e) => {
            eprintln!("Error: {e}");
            return ExitCode::from(4);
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

    let mut writer = PipeWriter::new(io::stdout().lock());

    let status = if args.explain {
        run_explain(args.selector.as_deref(), &mut writer)?
    } else {
        let query = match args.selector {
            Some(ref selector) => Query::single(selector)?,
            None => Query::named(&args.parse_selects())?,
        };
        let extractor = Extractor {
            query,
            attribute: args.attribute.as_deref(),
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

#[cfg_attr(not(feature = "url"), expect(unused_variables, reason = "only `--url` needs the args"))]
fn run_repl(args: &Args) -> anyhow::Result<Status> {
    let repl = repl::Repl::new();
    #[cfg(feature = "url")]
    let repl = repl.with_fetch_config(fetch_config(args));
    let mut repl = repl;

    // The session ends with its reader, rather than going on to read commands nobody sees.
    match repl.run(io::stdin().lock(), &mut io::stdout()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(e.into()),
        _ => Ok(Status::Matched),
    }
}

fn run_explain(selector: Option<&str>, writer: &mut dyn Write) -> anyhow::Result<Status> {
    let selector = selector.context("--explain requires a selector")?;
    let explanation = explain(selector).map_err(|e| anyhow::anyhow!("Invalid selector: {e}"))?;
    writeln!(writer, "{}", explanation.format())?;
    Ok(Status::Matched)
}

fn make_output(args: &Args) -> Box<dyn Output> {
    let use_color = match args.color {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => io::stdout().is_terminal(),
    };
    let delimiter = if args.null { b'\0' } else { b'\n' };

    match args.output {
        OutputFormat::Text => Box::new(TextOutput { delimiter, color: use_color }),
        OutputFormat::Json => Box::new(JsonOutput { pretty: args.pretty }),
        OutputFormat::Html => Box::new(HtmlOutput { delimiter }),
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

/// The document given by `--url`, or else read from stdin.
#[cfg_attr(not(feature = "url"), expect(unused_variables, reason = "only `--url` needs the args"))]
fn read_input(args: &Args) -> anyhow::Result<String> {
    #[cfg(feature = "url")]
    if let Some(ref url) = args.url {
        return Ok(fetch::fetch_url(url, &fetch_config(args))?);
    }

    let mut html = String::new();
    io::stdin().read_to_string(&mut html)?;
    Ok(html)
}

fn run_single(
    args: &Args,
    extractor: &Extractor<'_>,
    output: &dyn Output,
    writer: &mut dyn Write,
) -> anyhow::Result<Status> {
    let matches = extractor.extract(&read_input(args)?)?;
    output.format(writer, &matches, None)?;
    Ok(Status::of_matches(!matches.is_empty()))
}

fn run_files(
    args: &Args,
    extractor: &Extractor<'_>,
    output: &dyn Output,
    writer: &mut dyn Write,
) -> anyhow::Result<Status> {
    let mut found = false;
    let mut failed = false;

    for file_result in batch::process_files(&args.files, extractor, args.parallel)? {
        match file_result.result {
            Ok(matches) => {
                found |= !matches.is_empty();
                // Named results are written even when empty, so every file keeps its columns.
                if matches!(matches, Matches::Named(_)) || !matches.is_empty() {
                    let filename = args.show_filename().then_some(file_result.filename.as_str());
                    output.format(writer, &matches, filename)?;
                }
            }
            Err(e) => {
                failed = true;
                if !args.quiet {
                    eprintln!("{}: {e}", file_result.filename);
                }
            }
        }
    }

    Ok(if failed { Status::Failed } else { Status::of_matches(found) })
}
