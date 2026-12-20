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
use extract::Capture;
use is_terminal::IsTerminal;
use output::{CsvOutput, HtmlOutput, JsonOutput, Output, TextOutput};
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
        Ok(found) => {
            if found {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            if !args.quiet {
                eprintln!("Error: {e}");
            }
            ExitCode::from(2)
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

fn run(args: &Args) -> anyhow::Result<bool> {
    if args.interactive {
        let repl = repl::Repl::new();
        #[cfg(feature = "url")]
        let repl = repl.with_fetch_config(fetch_config(args));
        let mut repl = repl;
        repl.run(io::stdin().lock(), &mut io::stdout())?;
        return Ok(true);
    }

    if args.explain {
        return run_explain(args.selector.as_deref());
    }

    let output = make_output(args);
    let mut writer = io::stdout().lock();

    let found_any = if args.files.is_empty() {
        run_single(args, output.as_ref(), &mut writer)?
    } else if let Some(ref selector) = args.selector {
        run_files(args, selector, output.as_ref(), &mut writer)?
    } else {
        run_files_named(args, output.as_ref(), &mut writer)?
    };

    writer.flush()?;
    Ok(found_any)
}

fn run_explain(selector: Option<&str>) -> anyhow::Result<bool> {
    let selector = selector.context("--explain requires a selector")?;
    let explanation = explain(selector).map_err(|e| anyhow::anyhow!("Invalid selector: {e}"))?;
    println!("{}", explanation.format());
    Ok(true)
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

fn run_single(args: &Args, output: &dyn Output, writer: &mut dyn Write) -> anyhow::Result<bool> {
    let html = read_input(args)?;
    let attribute = args.attribute.as_deref();
    let capture = Capture::from(args.output);

    if let Some(ref selector) = args.selector {
        let results = extract::extract(&html, selector, attribute, args.first, capture)?;
        output.format_single(writer, &results, None)?;
        Ok(!results.is_empty())
    } else {
        let selectors = args.parse_selects();
        let results = extract::extract_named(&html, &selectors, attribute, args.first, capture)?;
        output.format_named(writer, &results, None)?;
        Ok(results.values().any(|v| !v.is_empty()))
    }
}

fn run_files(
    args: &Args,
    selector: &str,
    output: &dyn Output,
    writer: &mut dyn Write,
) -> anyhow::Result<bool> {
    let results = batch::process_files(
        &args.files,
        selector,
        args.attribute.as_deref(),
        args.first,
        Capture::from(args.output),
        args.parallel,
    )?;
    let mut found_any = false;

    for file_result in results {
        match file_result.result {
            Ok(extractions) if !extractions.is_empty() => {
                found_any = true;
                let filename = args.show_filename().then_some(file_result.filename.as_str());
                output.format_single(writer, &extractions, filename)?;
            }
            Err(e) if !args.quiet => {
                eprintln!("{}: {e}", file_result.filename);
            }
            Ok(_) | Err(_) => {}
        }
    }

    Ok(found_any)
}

fn run_files_named(
    args: &Args,
    output: &dyn Output,
    writer: &mut dyn Write,
) -> anyhow::Result<bool> {
    let results = batch::process_files_named(
        &args.files,
        &args.parse_selects(),
        args.attribute.as_deref(),
        args.first,
        Capture::from(args.output),
        args.parallel,
    )?;
    let mut found_any = false;

    for file_result in results {
        match file_result.result {
            Ok(extractions) => {
                found_any |= extractions.values().any(|v| !v.is_empty());
                let filename = args.show_filename().then_some(file_result.filename.as_str());
                output.format_named(writer, &extractions, filename)?;
            }
            Err(e) if !args.quiet => {
                eprintln!("{}: {e}", file_result.filename);
            }
            Err(_) => {}
        }
    }

    Ok(found_any)
}
