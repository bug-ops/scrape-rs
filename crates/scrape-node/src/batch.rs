//! Parallel parsing of several documents.

#![expect(clippy::needless_pass_by_value, reason = "napi extracts arguments by value")]

use napi::bindgen_prelude::*;
use napi_derive::napi;

use crate::{
    config::{SoupConfig, options_from_arg},
    encoding::DecodeOptions,
    soup::Soup,
};

/// Parse multiple HTML documents in parallel.
///
/// Uses Rayon for parallel processing. Provides significant speedup
/// when parsing many documents.
///
/// @param documents - Array of HTML strings to parse
/// @param config - Optional parsing configuration
/// @returns Array of Soup instances in the same order as input
///
/// @example
/// ```javascript
/// import { parseBatch } from '@fast-scrape/node';
///
/// const htmls = ['<div>A</div>', '<div>B</div>', '<div>C</div>'];
/// const soups = parseBatch(htmls);
/// const texts = soups.map(s => s.find('div').text);
/// // texts: ['A', 'B', 'C']
/// ```
///
/// # Errors
///
/// Returns an error naming the first document that fails to parse.
#[napi(js_name = "parseBatch")]
pub fn parse_batch(
    documents: Vec<String>,
    #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
) -> Result<Vec<Soup>> {
    let core_config = SoupConfig::core_from_arg(config)?;
    let soups = parse_documents(&documents, &core_config)?;
    Ok(soups.into_iter().map(Soup::from_core).collect())
}

/// Decode and parse multiple HTML documents given as bytes, in parallel.
///
/// @param documents - Array of documents, each as bytes
/// @param options - Optional decoding hints, applied to every document as by `Soup.fromBytes`
/// @param config - Optional parsing configuration
/// @returns Array of Soup instances in the same order as input; each `encoding` says how its
///   bytes were decoded
///
/// # Errors
///
/// Returns an error if an argument is rejected, or naming the first document that fails to
/// parse.
#[napi(js_name = "parseBatchBytes")]
pub fn parse_batch_bytes(
    #[napi(ts_arg_type = "Array<Buffer>")] documents: Vec<Unknown<'_>>,
    #[napi(ts_arg_type = "DecodeOptions | undefined | null")] options: Option<Unknown<'_>>,
    #[napi(ts_arg_type = "SoupConfig | undefined | null")] config: Option<Unknown<'_>>,
) -> Result<Vec<Soup>> {
    let options: DecodeOptions = options_from_arg(options, "options")?;
    let core_config = SoupConfig::core_from_arg(config)?;
    // Read after the options and copied, as by `Soup.fromBytes`.
    let documents = documents
        .into_iter()
        .map(|data| Buffer::from_unknown(data).map(|buffer| buffer.to_vec()))
        .collect::<Result<Vec<_>>>()?;
    let documents: Vec<&[u8]> = documents.iter().map(Vec::as_slice).collect();

    let results =
        scrape_core::parallel::parse_batch_bytes(&documents, &options.to_core(), &core_config);
    Ok(name_failures(results)?.into_iter().map(Soup::from_decoded).collect())
}

/// Parses `documents` in parallel, naming the first one that fails.
pub fn parse_documents(
    documents: &[String],
    config: &scrape_core::SoupConfig,
) -> Result<Vec<scrape_core::Soup>> {
    let documents: Vec<&str> = documents.iter().map(String::as_str).collect();

    name_failures(scrape_core::parallel::parse_batch_with_config(&documents, config))
}

/// Fails with the first document of a batch that did not parse.
fn name_failures<T>(results: Vec<scrape_core::ParseResult<T>>) -> Result<Vec<T>> {
    results
        .into_iter()
        .enumerate()
        .map(|(index, result)| {
            result.map_err(|e| Error::new(Status::InvalidArg, format!("document {index}: {e}")))
        })
        .collect()
}
