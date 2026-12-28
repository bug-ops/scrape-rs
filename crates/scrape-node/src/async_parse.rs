//! Promise-returning variants of the parse functions.
//!
//! Arguments are read on the JavaScript thread, so a rejected argument throws synchronously;
//! file reading and parsing run on the libuv thread pool and reject the promise.

use napi::{Task, bindgen_prelude::*};
use napi_derive::napi;
use scrape_core::Soup as CoreSoup;

use crate::{
    batch::parse_documents,
    config::SoupConfig,
    soup::{Soup, parse_document, read_file},
};

/// Where a single document comes from.
pub enum Source {
    Html(String),
    File(String),
}

/// Parses one document off the JavaScript thread.
pub struct ParseTask {
    source: Source,
    config: scrape_core::SoupConfig,
}

impl Task for ParseTask {
    type Output = CoreSoup;
    type JsValue = Soup;

    fn compute(&mut self) -> Result<Self::Output> {
        let config = self.config.clone();
        match &self.source {
            Source::Html(html) => parse_document(html, config),
            Source::File(path) => parse_document(&read_file(path)?, config),
        }
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
        Ok(Soup::from_core(output))
    }
}

/// Parses several documents off the JavaScript thread.
pub struct BatchTask {
    documents: Vec<String>,
    config: scrape_core::SoupConfig,
}

impl Task for BatchTask {
    type Output = Vec<CoreSoup>;
    type JsValue = Vec<Soup>;

    fn compute(&mut self) -> Result<Self::Output> {
        parse_documents(&self.documents, &self.config)
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
        Ok(output.into_iter().map(Soup::from_core).collect())
    }
}

#[napi]
impl Soup {
    /// Parse an HTML string without blocking the event loop.
    ///
    /// @param html - HTML string to parse
    /// @param config - Optional parsing configuration
    /// @param signal - Optional signal that cancels the parse only while it waits for a thread,
    ///   rejecting the promise. A parse that has started finishes and the promise resolves, so
    ///   `AbortSignal.timeout` does not limit the time of a parse
    /// @returns A promise of what `new Soup(html, config)` returns
    ///
    /// # Errors
    ///
    /// Throws if an argument is rejected; the promise rejects if parsing fails.
    #[napi(js_name = "parseAsync", ts_return_type = "Promise<Soup>")]
    pub fn parse_async(
        html: String,
        #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
        signal: Option<AbortSignal>,
    ) -> Result<AsyncTask<ParseTask>> {
        let task =
            ParseTask { source: Source::Html(html), config: SoupConfig::core_from_arg(config)? };
        Ok(AsyncTask::with_optional_signal(task, signal))
    }

    /// Read and parse a file without blocking the event loop.
    ///
    /// @param path - Path to the HTML file
    /// @param config - Optional parsing configuration
    /// @param signal - Optional signal that cancels the work only while it waits for a thread,
    ///   as for `parseAsync`; a started read and parse finish and the promise resolves
    /// @returns A promise of what `Soup.fromFile(path, config)` returns
    ///
    /// # Errors
    ///
    /// Throws if an argument is rejected; the promise rejects if reading or parsing fails.
    #[napi(js_name = "fromFileAsync", ts_return_type = "Promise<Soup>")]
    pub fn from_file_async(
        path: String,
        #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
        signal: Option<AbortSignal>,
    ) -> Result<AsyncTask<ParseTask>> {
        let task =
            ParseTask { source: Source::File(path), config: SoupConfig::core_from_arg(config)? };
        Ok(AsyncTask::with_optional_signal(task, signal))
    }
}

/// Parse multiple HTML documents in parallel without blocking the event loop.
///
/// @param documents - Array of HTML strings to parse
/// @param config - Optional parsing configuration
/// @param signal - Optional signal that cancels the batch only while it waits for a thread, as
///   for `Soup.parseAsync`; a started batch finishes and the promise resolves
/// @returns A promise of what `parseBatch(documents, config)` returns
///
/// # Errors
///
/// Throws if an argument is rejected; the promise rejects naming the first document that fails
/// to parse.
#[napi(js_name = "parseBatchAsync", ts_return_type = "Promise<Array<Soup>>")]
pub fn parse_batch_async(
    documents: Vec<String>,
    #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
    signal: Option<AbortSignal>,
) -> Result<AsyncTask<BatchTask>> {
    let task = BatchTask { documents, config: SoupConfig::core_from_arg(config)? };
    Ok(AsyncTask::with_optional_signal(task, signal))
}
