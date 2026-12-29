"""
scrape_rs - High-performance HTML parsing library.

A Rust-powered HTML parser with BeautifulSoup-like API.

Example:
    >>> from scrape_rs import Soup
    >>> soup = Soup("<div class='hello'>World</div>")
    >>> print(soup.find("div").text)
    World
"""

from scrape_rs._core import (
    CompiledSelector,
    EncodingReport,
    Soup,
    SoupConfig,
    StreamingComment,
    StreamingDoctype,
    StreamingDocumentEnd,
    StreamingElement,
    StreamingEndTag,
    StreamingPassThrough,
    StreamingSoup,
    Tag,
    __version__,
    compile_selector,
    parse_batch,
    parse_batch_bytes,
)

__all__ = [
    "CompiledSelector",
    "EncodingReport",
    "Soup",
    "SoupConfig",
    "StreamingComment",
    "StreamingDoctype",
    "StreamingDocumentEnd",
    "StreamingElement",
    "StreamingEndTag",
    "StreamingPassThrough",
    "StreamingSoup",
    "Tag",
    "compile_selector",
    "parse_batch",
    "parse_batch_bytes",
    "__version__",
]
