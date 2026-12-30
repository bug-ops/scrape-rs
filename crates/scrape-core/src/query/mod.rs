//! Query engine for finding elements in the DOM.
//!
//! This module provides various ways to query the DOM tree:
//!
//! - **CSS Selectors**: Standard CSS selector syntax via the `selectors` crate
//! - **Filters**: BeautifulSoup-style attribute filtering
//!
//! # CSS Selectors
//!
//! Use [`find`] and [`find_all`] to query by CSS selector:
//!
//! ```rust
//! use scrape_core::{
//!     Html5everParser, Parser,
//!     query::{find, find_all},
//! };
//!
//! let parser = Html5everParser;
//! let doc = parser.parse("<div class=\"item\"><span>A</span></div>").unwrap();
//!
//! // Find first element matching selector
//! let span = find(&doc, "div.item span").unwrap();
//!
//! // Find all matching elements
//! let items = find_all(&doc, ".item").unwrap();
//! ```
//!
//! # Attribute Filters
//!
//! Use [`Filter`] for BeautifulSoup-style queries:
//!
//! ```rust
//! use scrape_core::{
//!     Html5everParser, Parser,
//!     query::{Filter, find_by_filter},
//! };
//!
//! let parser = Html5everParser;
//! let doc = parser.parse("<div class=\"item\" data-id=\"123\">text</div>").unwrap();
//!
//! let filter = Filter::new().tag("div").class("item").attr("data-id", "123");
//!
//! let results = find_by_filter(&doc, &filter);
//! ```
//!
//! # Supported CSS Selectors
//!
//! | Selector | Example | Description |
//! |----------|---------|-------------|
//! | Type | `div` | Matches elements by tag name |
//! | Class | `.foo` | Matches elements with class |
//! | ID | `#bar` | Matches element by ID |
//! | Universal | `*` | Matches all elements |
//! | Attribute | `[href]` | Matches elements with attribute |
//! | Attribute value | `[type="text"]` | Matches attribute with value |
//! | Attribute operators | `[href^="https"]` | Also `~=`, `\|=`, `$=` and `*=` |
//! | Case-insensitive value | `[data-id="abc" i]` | Matches the value ignoring ASCII case |
//! | Selector list | `h1, h2` | Matches any selector of the list, in document order |
//! | Descendant | `div span` | Matches descendants |
//! | Child | `div > span` | Matches direct children |
//! | Adjacent sibling | `h1 + p` | Matches adjacent sibling |
//! | General sibling | `h1 ~ p` | Matches following siblings |
//! | :first-child | `li:first-child` | First child element |
//! | :last-child | `li:last-child` | Last child element |
//! | :only-child | `li:only-child` | The only child element |
//! | :first-of-type, :last-of-type, :only-of-type | `p:first-of-type` | The same among siblings of one type |
//! | :root | `:root` | The root element |
//! | :nth-child | `li:nth-child(2n)` | Nth child element |
//! | :nth-last-child | `li:nth-last-child(1)` | Nth child element from the end |
//! | :nth-of-type, :nth-last-of-type | `p:nth-of-type(2)` | Nth among siblings of one type |
//! | :scope | `:scope > li` | The element a scoped query starts from, else the root |
//! | :empty | `div:empty` | Elements with no children |
//! | :not() | `div:not(.hidden)` | Negation |
//! | :has() | `li:has(> a)` | Elements with a matching relative |
//! | :is(), :where() | `:is(h1, h2) a` | Any selector of the list; `:where` adds no specificity |
//! | :nth-child(of S) | `li:nth-child(2 of .a)` | Nth among the siblings matching `S` |
//! | :link, :any-link | `a:link` | Links |
//! | :checked, :selected | `input:checked` | Ticked boxes and chosen options; `:selected` is an extension |
//! | :disabled, :enabled | `input:disabled` | With the rules of `fieldset` and `optgroup` |
//! | :required, :optional | `input:required` | Form fields |
//! | :read-only | `input:read-only` | All but writable controls and editable content |
//! | :lang() | `p:lang(de, en)` | Language of the nearest `lang` or `xml:lang` |
//! | :-scrape-contains() | `td:-scrape-contains("Price")` | Extension: case-sensitive substring of the text |
//!
//! An invalid argument makes the whole selector invalid, and `:has()` cannot be nested. A selector
//! string with more than 256 combinators in total, nested lists included, is invalid too. A
//! selector with `:has()` or `of S` takes time in proportion to the number of elements within one
//! query, see [`CompiledSelector`] for the costs that remain.
//!
//! States come from the markup alone. Links match in any namespace, the form states and `:lang()`
//! match HTML elements. `:lang()` compares by the extended
//! filtering of RFC 4647 and ignores a `content-language` `meta`. `:-scrape-contains()` takes one
//! quoted, non-empty string and reads the whole subtree of each element it is tried on, so its
//! cost grows with the number of nodes times the depth.

mod compiled;
mod error;
mod explain;
mod extraction;
mod filter;
mod find;
mod matcher;
mod pseudo;
mod selector;
mod specificity;
mod text;

#[cfg(feature = "streaming")]
pub(crate) use compiled::Comparison;
pub use compiled::{CompiledSelector, compile_selector};
pub use error::{QueryError, QueryResult};
pub use explain::{OptimizationHint, SelectorExplanation, explain, explain_with_document};
pub use extraction::{select_attr, select_attr_within, select_text, select_text_within};
pub(crate) use filter::lists_class;
pub use filter::{Filter, find_by_filter, find_first_by_filter};
pub use find::{
    find, find_all, find_all_compiled, find_all_within, find_all_within_compiled, find_compiled,
    find_within, find_within_compiled,
};
pub(crate) use matcher::Matcher;
pub(crate) use selector::{matches_selector, parse_selector};
pub use specificity::Specificity;
pub use text::TextNodesIter;
