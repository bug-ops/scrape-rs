//! Parallel parsing of several documents.

#![expect(clippy::needless_pass_by_value, reason = "napi extracts arguments by value")]

use napi::bindgen_prelude::*;
use napi_derive::napi;

use crate::{config::SoupConfig, soup::Soup};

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

/// Parses `documents` in parallel, naming the first one that fails.
pub fn parse_documents(
    documents: &[String],
    config: &scrape_core::SoupConfig,
) -> Result<Vec<scrape_core::Soup>> {
    let documents: Vec<&str> = documents.iter().map(String::as_str).collect();

    scrape_core::parallel::parse_batch_with_config(&documents, config)
        .into_iter()
        .enumerate()
        .map(|(index, result)| {
            result.map_err(|e| Error::new(Status::InvalidArg, format!("document {index}: {e}")))
        })
        .collect()
}
