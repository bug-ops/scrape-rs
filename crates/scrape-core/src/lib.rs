//! # scrape-core
//!
//! High-performance HTML parsing library with CSS selector support.
//!
//! This crate provides the core functionality for parsing HTML documents
//! and querying them using CSS selectors. It is designed to be fast,
//! memory-efficient, and spec-compliant.
//!
//! ## Quick Start
//!
//! ```rust
//! use scrape_core::{Html5everParser, Parser, Soup, SoupConfig};
//!
//! // Parse HTML using Soup (high-level API)
//! let html = "<html><body><div class=\"product\">Hello</div></body></html>";
//! let soup = Soup::parse(html);
//!
//! // Find elements using CSS selectors
//! if let Ok(Some(div)) = soup.find("div.product") {
//!     assert_eq!(div.text(), "Hello");
//! }
//!
//! // Or use the parser directly (low-level API)
//! let parser = Html5everParser;
//! let document = parser.parse(html).unwrap();
//! assert!(document.root().is_some());
//! ```
//!
//! ## Features
//!
//! - **Fast parsing**: Built on `html5ever` for spec-compliant HTML5 parsing
//! - **CSS selectors**: matched by the `selectors` crate, see the [supported
//!   selectors](query#supported-css-selectors)
//! - **Memory efficient**: Arena-based allocation for DOM nodes
//!
//! ## CSS Selector Support
//!
//! The query engine supports most CSS3 selectors:
//!
//! ```rust
//! use scrape_core::Soup;
//!
//! let html = r#"
//!     <div class="container">
//!         <ul id="list">
//!             <li class="item active">One</li>
//!             <li class="item">Two</li>
//!             <li class="item">Three</li>
//!         </ul>
//!     </div>
//! "#;
//! let soup = Soup::parse(html);
//!
//! // Type selector
//! let divs = soup.find_all("div").unwrap();
//!
//! // Class selector
//! let items = soup.find_all(".item").unwrap();
//!
//! // ID selector
//! let list = soup.find("#list").unwrap();
//!
//! // Compound selector
//! let active = soup.find("li.item.active").unwrap();
//!
//! // Descendant combinator
//! let nested = soup.find_all("div li").unwrap();
//!
//! // Child combinator
//! let direct = soup.find_all("ul > li").unwrap();
//!
//! // Attribute selectors
//! let with_id = soup.find_all("[id]").unwrap();
//!
//! // Relational and logical pseudo-classes
//! let lists = soup.find_all("ul:has(> li.active)").unwrap();
//! let second = soup.find_all("li:nth-child(2 of .item)").unwrap();
//! let either = soup.find_all(":is(ul, ol) > li").unwrap();
//! ```
//!
//! ## Cargo Features
//!
//! None is enabled by default; `full` turns on all of them.
//!
//! - `encoding`: parsing of bytes in any encoding of the WHATWG Encoding Standard
//! - `parallel`: batch processing with Rayon
//! - `streaming`: the streaming parser
//! - `xml`: XML parsing with `Soup::parse_xml`
//!
//! ## Debug Builds
//!
//! With debug assertions on, the `selectors` crate recounts sibling positions without its cache,
//! so `:nth-*` selectors take quadratic time on long lists of siblings. Release builds are not
//! affected. A profile override in a dependency does not apply to the crates that use it, so add
//! this to the `Cargo.toml` of your workspace if debug builds are too slow:
//!
//! ```toml
//! [profile.dev.package.selectors]
//! debug-assertions = false
//! ```

#![forbid(unsafe_code)]

mod config;
mod dom;
#[cfg(feature = "encoding")]
mod encoding;
mod error;
#[cfg(feature = "parallel")]
pub mod parallel;
mod parser;
pub mod query;
pub mod serialize;
mod soup;
#[cfg(feature = "streaming")]
pub mod streaming;
mod tag;
mod text;
pub mod utils;

// Configuration
pub use config::{SoupConfig, SoupConfigBuilder};
// DOM types
pub use dom::{
    AncestorsIter, Attributes, AttributesIter, Building, ChildrenIter, DescendantsIter, Document,
    DocumentImpl, DocumentIndex, DocumentState, ElementAncestorsIter, ElementChildrenIter,
    ElementDescendantsIter, ElementNextSiblingsIter, ElementPrevSiblingsIter, ElementSiblingsIter,
    MutableState, Namespace, NextSiblingsIter, Node, NodeId, NodeKind, PrevSiblingsIter, Queryable,
    QueryableState, Sealed, SiblingsIter, TagId,
};
// Byte input
#[cfg(feature = "encoding")]
pub use encoding::{DecodeOptions, EncodingReport, EncodingSource};
// Error types
pub use error::{Error, Result, SourcePosition, SourceSpan, SpanContext};
// Parser types
pub use parser::{Html5everParser, ParseError, ParseResult, Parser};
// Query types
pub use query::{
    CompiledSelector, Filter, OptimizationHint, QueryError, QueryResult, SelectorExplanation,
    Specificity, TextNodesIter, compile_selector, explain, explain_with_document,
};
// Serialization utilities
pub use serialize::{HtmlSerializer, collect_text, serialize_inner_html, serialize_node};
// High-level API
pub use soup::Soup;
#[cfg(feature = "streaming")]
pub use streaming::{
    ContentType, DetachedElement, MemoryLimitAction, SlotRefusal, StreamSlot, StreamingComment,
    StreamingConfig, StreamingDoctype, StreamingDocumentEnd, StreamingElement, StreamingEndTag,
    StreamingFailure, StreamingPassThrough, StreamingSoup, StreamingStats, state,
};
pub use tag::Tag;
pub use text::TextOptions;
// HTML utilities
pub use utils::{escape_attr, escape_text, is_void_element};
