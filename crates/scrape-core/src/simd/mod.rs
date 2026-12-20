//! Byte-scanning and substring-search helpers built on the [`memchr`] crate.
//!
//! The scanners ([`find_tag_start`], [`find_text`], ...) delegate to `memchr`, which picks a
//! vectorized or scalar implementation on its own. The class helpers ([`contains_class`],
//! [`split_classes`]) are allocation-free scalar loops.
//!
//! The HTML parser and the selector engine do not call these helpers; they are standalone
//! utilities for callers that scan raw bytes or class attributes themselves.
//!
//! # Feature Flag
//!
//! This module is gated behind the `simd` feature:
//!
//! ```toml
//! [dependencies]
//! scrape-core = { version = "0.2", features = ["simd"] }
//! ```
//!
//! # Examples
//!
//! ```rust
//! # #[cfg(feature = "simd")]
//! use scrape_core::simd::{contains_class, find_tag_start, find_text};
//!
//! # #[cfg(feature = "simd")]
//! # fn example() {
//! // Byte scanning
//! let html = b"<div>Hello</div>";
//! assert_eq!(find_tag_start(html), Some(0));
//!
//! // Class matching
//! let classes = "container flex-row justify-center";
//! assert!(contains_class(classes, "flex-row"));
//!
//! // Text search
//! let content = b"Hello World";
//! assert_eq!(find_text(content, b"World"), Some(6));
//! # }
//! ```

mod scan;
mod text;
mod whitespace;

pub use scan::{
    find_attr_delimiter, find_close_tag, find_self_close, find_tag_end, find_tag_start,
    scan_until_any,
};
pub use text::{TextFinder, contains_text, count_text, find_text, find_text_all};
pub use whitespace::{ClassIter, contains_class, split_classes};

/// Returns a string describing the CPU target the helpers run on.
///
/// The value reflects the detected architecture and instruction-set extensions. It is a
/// diagnostic label only: the actual vectorization is chosen internally by `memchr`, and the
/// class helpers are scalar regardless of the label.
///
/// # Examples
///
/// ```rust
/// # #[cfg(feature = "simd")]
/// # fn example() {
/// use scrape_core::simd::simd_impl;
///
/// println!("Target label (memchr selects the backend): {}", simd_impl());
/// # }
/// ```
#[must_use]
pub fn simd_impl() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("avx2") {
            return "x86_64/AVX2";
        }
        if is_x86_feature_detected!("sse4.2") {
            return "x86_64/SSE4.2";
        }
        "x86_64/SSE2"
    }

    #[cfg(target_arch = "aarch64")]
    {
        "aarch64/NEON"
    }

    #[cfg(target_arch = "wasm32")]
    {
        #[cfg(target_feature = "simd128")]
        {
            "wasm32/SIMD128"
        }
        #[cfg(not(target_feature = "simd128"))]
        {
            "wasm32/scalar"
        }
    }

    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "wasm32")))]
    {
        "scalar"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simd_impl_returns_string() {
        let impl_name = simd_impl();
        assert_ne!(impl_name.len(), 0);
    }
}
