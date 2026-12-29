//! Python bindings for scrape-rs.
//!
//! This module provides Python bindings for the scrape-core library using PyO3.

use pyo3::{
    exceptions::{PyRuntimeError, PyValueError},
    prelude::*,
    pybacked::PyBackedBytes,
};
use rayon::ThreadPoolBuilder;
use scrape_core::{
    ParseError,
    parallel::{parse_batch_bytes as parse_bytes_in_parallel, parse_batch_with_config},
};

mod config;
mod encoding;
mod error;
mod selector;
mod soup;
mod streaming;
mod tag;

use config::PySoupConfig;
use encoding::{PyEncodingReport, decode_options};
use selector::PyCompiledSelector;
use soup::PySoup;
use streaming::{
    PyStreamingComment, PyStreamingDoctype, PyStreamingDocumentEnd, PyStreamingElement,
    PyStreamingEndTag, PyStreamingPassThrough, PyStreamingSoup,
};
use tag::{PyTag, PyTagIterator};

/// Parse multiple HTML documents in parallel.
///
/// Uses Rayon for parallel processing. The GIL is released during parsing
/// for better concurrency with other Python threads.
///
/// Args:
///     documents: List of HTML strings to parse.
///     n_threads: Optional number of threads (defaults to CPU count).
///         Each call with a value builds its own thread pool of that size.
///     config: Optional parsing configuration, applied to every document.
///
/// Returns:
///     List of Soup instances in the same order as input.
///
/// Example:
///     >>> htmls = ["<div>A</div>", "<div>B</div>", "<div>C</div>"]
///     >>> soups = parse_batch(htmls)
///     >>> texts = [s.find("div").text for s in soups]
///     # Returns: A, B, C
#[pyfunction]
#[pyo3(signature = (documents, n_threads=None, config=None))]
#[expect(clippy::needless_pass_by_value, reason = "PyO3 extracts arguments by value")]
fn parse_batch(
    py: Python<'_>,
    documents: Vec<String>,
    n_threads: Option<usize>,
    config: Option<&PySoupConfig>,
) -> PyResult<Vec<PySoup>> {
    let core_config = config.map_or_default(PySoupConfig::to_core);
    let parse = || {
        let documents: Vec<&str> = documents.iter().map(String::as_str).collect();
        parse_batch_with_config(&documents, &core_config)
    };

    wrap_batch(in_pool(py, n_threads, parse)?, PySoup::from_core)
}

/// Decode and parse multiple HTML documents given as bytes, in parallel.
///
/// Args:
///     documents: List of documents, each as bytes.
///     encoding: Label from the transport, applied to every document; as for
///         `Soup.from_bytes`.
///     fallback: Encoding used when nothing declares one, as for
///         `Soup.from_bytes`.
///     n_threads: Optional number of threads, as for `parse_batch`.
///     config: Optional parsing configuration, applied to every document.
///
/// Returns:
///     List of Soup instances in the same order as input; each `encoding` says
///     how its bytes were decoded.
///
/// Raises:
///     ValueError: If a document fails to parse; names the first failing index.
///     RuntimeError: If the thread pool cannot be created.
#[pyfunction]
#[pyo3(signature = (documents, encoding=None, *, fallback=None, n_threads=None, config=None))]
#[expect(clippy::needless_pass_by_value, reason = "PyO3 extracts arguments by value")]
fn parse_batch_bytes(
    py: Python<'_>,
    documents: Vec<PyBackedBytes>,
    encoding: Option<&str>,
    fallback: Option<&str>,
    n_threads: Option<usize>,
    config: Option<&PySoupConfig>,
) -> PyResult<Vec<PySoup>> {
    let core_config = config.map_or_default(PySoupConfig::to_core);
    let options = decode_options(encoding, fallback);
    let parse = || {
        let documents: Vec<&[u8]> = documents.iter().map(|data| &**data).collect();
        parse_bytes_in_parallel(&documents, &options, &core_config)
    };

    wrap_batch(in_pool(py, n_threads, parse)?, PySoup::from_decoded)
}

/// Runs a batch parse detached from the interpreter, on a pool of `n_threads` if given.
fn in_pool<T: Send>(
    py: Python<'_>,
    n_threads: Option<usize>,
    parse: impl FnOnce() -> T + Send,
) -> PyResult<T> {
    match n_threads {
        Some(threads) => py
            .detach(|| {
                ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()
                    .map(|pool| pool.install(parse))
            })
            .map_err(|e| PyRuntimeError::new_err(e.to_string())),
        None => Ok(py.detach(parse)),
    }
}

/// Wraps the documents of a batch, raising for the first one that failed.
fn wrap_batch<T>(
    results: Vec<Result<T, ParseError>>,
    wrap: fn(T) -> PySoup,
) -> PyResult<Vec<PySoup>> {
    results
        .into_iter()
        .enumerate()
        .map(|(index, result)| {
            result.map(wrap).map_err(|e| PyValueError::new_err(format!("document {index}: {e}")))
        })
        .collect()
}

/// Compile a CSS selector string for efficient repeated use.
///
/// Args:
///     selector: CSS selector string to compile.
///
/// Returns:
///     A CompiledSelector instance.
///
/// Raises:
///     ValueError: If the selector syntax is invalid.
///
/// Example:
///     >>> from scrape_rs import compile_selector
///     >>> selector = compile_selector("div.item > span")
///     >>> print(selector.source)
///     div.item > span
#[pyfunction]
fn compile_selector(selector: &str) -> PyResult<PyCompiledSelector> {
    PyCompiledSelector::compile(selector)
}

/// Python module definition.
///
/// `gil_used = false` holds because every exposed class is `Send + Sync`, holds no unsynchronized
/// shared state, and mutation (`SoupConfig` setters) goes through PyO3's atomic borrow checking.
#[pymodule(gil_used = false)]
#[pyo3(name = "_core")]
fn core_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySoupConfig>()?;
    m.add_class::<PySoup>()?;
    m.add_class::<PyTag>()?;
    m.add_class::<PyTagIterator>()?;
    m.add_class::<PyCompiledSelector>()?;
    m.add_class::<PyEncodingReport>()?;
    m.add_class::<PyStreamingSoup>()?;
    m.add_class::<PyStreamingElement>()?;
    m.add_class::<PyStreamingDoctype>()?;
    m.add_class::<PyStreamingComment>()?;
    m.add_class::<PyStreamingDocumentEnd>()?;
    m.add_class::<PyStreamingEndTag>()?;
    m.add_class::<PyStreamingPassThrough>()?;
    m.add_function(wrap_pyfunction!(parse_batch, m)?)?;
    m.add_function(wrap_pyfunction!(parse_batch_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(compile_selector, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
