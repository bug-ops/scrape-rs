//! Fragment parsing with an arbitrary context element.
//!
//! The first line of the input names the context, the rest is the fragment.

#![no_main]

use libfuzzer_sys::fuzz_target;
use scrape_core::{Soup, SoupConfig};

fuzz_target!(|input: &str| {
    let (context, html) = input.split_once('\n').unwrap_or(("body", input));
    let configs = [
        SoupConfig::default(),
        SoupConfig::builder()
            .max_depth(32)
            .strict_mode(true)
            .preserve_whitespace(true)
            .include_comments(true)
            .build(),
    ];

    for config in configs {
        if let Ok(soup) = Soup::parse_fragment_with_config(html, context, config) {
            let _ = soup.find_all("*");
            let _ = soup.text();
            let _ = soup.to_html();
        }
    }
});
