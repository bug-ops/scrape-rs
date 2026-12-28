//! Compiled selectors run against an arbitrary document.
//!
//! The first line of the input is the selector, the rest is the document.

#![no_main]

use libfuzzer_sys::fuzz_target;
use scrape_core::{CompiledSelector, Soup, explain};

fuzz_target!(|input: &str| {
    let (selector, html) = input.split_once('\n').unwrap_or((input, ""));
    let _ = explain(selector);
    let Ok(compiled) = CompiledSelector::compile(selector) else {
        return;
    };

    let soup = Soup::parse(html);
    let _ = soup.find_compiled(&compiled);
    for tag in soup.select_compiled(&compiled).into_iter().take(4) {
        let _ = tag.find_compiled(&compiled);
        let _ = tag.select_compiled(&compiled);
    }
});
