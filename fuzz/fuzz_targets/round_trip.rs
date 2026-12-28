//! Parse, serialize, parse again. Only a panic is a finding.

#![no_main]

use libfuzzer_sys::fuzz_target;
use scrape_core::Soup;

fuzz_target!(|html: &str| {
    let serialized = Soup::parse(html).to_html();
    let _ = Soup::parse(&serialized).to_html();

    let serialized = Soup::parse_fragment(html).to_html();
    let _ = Soup::parse_fragment(&serialized).to_html();
});
