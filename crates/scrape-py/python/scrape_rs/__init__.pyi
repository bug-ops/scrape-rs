"""Type stubs for scrape_rs."""

from collections.abc import Callable, Iterator
from typing import Literal, TypeVar, overload

_T = TypeVar("_T")

__version__: str

class SoupConfig:
    """Configuration options for HTML parsing."""

    max_depth: int
    strict_mode: bool
    preserve_whitespace: bool
    include_comments: bool

    def __init__(
        self,
        max_depth: int = 512,
        strict_mode: bool = False,
        preserve_whitespace: bool = False,
        include_comments: bool = False,
    ) -> None: ...
    def __repr__(self) -> str: ...

class EncodingReport:
    """How a document given as bytes was decoded."""

    @property
    def name(self) -> str:
        """Get the name of the encoding in the WHATWG Encoding Standard."""
        ...

    @property
    def source(self) -> Literal["bom", "caller", "meta", "fallback"]:
        """Get the rule that chose the encoding."""
        ...

    @property
    def had_replacements(self) -> bool:
        """Get whether malformed input was replaced with U+FFFD."""
        ...

    def __repr__(self) -> str: ...

class CompiledSelector:
    """A pre-compiled CSS selector for repeated matching."""

    @property
    def source(self) -> str:
        """Get the selector string it was compiled from."""
        ...

    def __repr__(self) -> str:
        """Get string representation for debugging."""
        ...

class Tag:
    """An HTML element in the document."""

    @property
    def name(self) -> str | None:
        """Get the tag name (e.g., 'div', 'span')."""
        ...

    @property
    def text(self) -> str:
        """Get text content of this element and all descendants."""
        ...

    @property
    def inner_html(self) -> str:
        """Get inner HTML content (excluding this element's tags)."""
        ...

    @property
    def outer_html(self) -> str:
        """Get outer HTML (including this element's tags)."""
        ...

    @property
    def attrs(self) -> dict[str, str]:
        """Get all attributes as a dictionary."""
        ...

    @property
    def classes(self) -> list[str]:
        """Get all CSS classes as a list."""
        ...

    @property
    def parent(self) -> Tag | None:
        """Get the parent element."""
        ...

    @property
    def children(self) -> list[Tag]:
        """Get all child elements."""
        ...

    @property
    def next_sibling(self) -> Tag | None:
        """Get the next sibling element."""
        ...

    @property
    def prev_sibling(self) -> Tag | None:
        """Get the previous sibling element."""
        ...

    @property
    def descendants(self) -> list[Tag]:
        """Get all descendant elements."""
        ...

    @overload
    def get(self, name: str) -> str | None:
        """Get attribute value by name, or None if not present."""
        ...

    @overload
    def get(self, name: str, default: _T) -> str | _T:
        """Get attribute value by name, or `default` unchanged if not present."""
        ...

    def has_attr(self, name: str) -> bool:
        """Check if attribute exists."""
        ...

    def has_class(self, class_name: str) -> bool:
        """Check if element has a specific CSS class."""
        ...

    def find(self, selector: str) -> Tag | None:
        """Find first descendant matching CSS selector."""
        ...

    def find_all(self, selector: str) -> list[Tag]:
        """Find all descendants matching CSS selector."""
        ...

    def select(self, selector: str) -> list[Tag]:
        """Find all descendants matching CSS selector (alias for find_all)."""
        ...

    @property
    def parents(self) -> list[Tag]:
        """Get all ancestor elements, nearest first."""
        ...

    @property
    def ancestors(self) -> list[Tag]:
        """Get all ancestor elements (alias for parents)."""
        ...

    @property
    def next_siblings(self) -> list[Tag]:
        """Get all following sibling elements."""
        ...

    @property
    def prev_siblings(self) -> list[Tag]:
        """Get all preceding sibling elements."""
        ...

    @property
    def siblings(self) -> list[Tag]:
        """Get all sibling elements."""
        ...

    def closest(self, selector: str) -> Tag | None:
        """Find the nearest ancestor matching a CSS selector."""
        ...

    def matches(self, selector: str) -> bool:
        """Check whether this element matches a CSS selector.

        Raises:
            ValueError: If selector syntax is invalid.
        """
        ...

    def matches_compiled(self, selector: CompiledSelector) -> bool:
        """Check whether this element matches a compiled selector."""
        ...

    def find_compiled(self, selector: CompiledSelector) -> Tag | None:
        """Find the first descendant matching a compiled selector."""
        ...

    def select_compiled(self, selector: CompiledSelector) -> list[Tag]:
        """Find all descendants matching a compiled selector."""
        ...

    def text_nodes(self) -> list[str]:
        """Get the descendant text nodes in document order."""
        ...

    def children_by_name(self, name: str) -> list[Tag]:
        """Get child elements by tag name, ignoring ASCII case."""
        ...

    def children_by_class(self, class_name: str) -> list[Tag]:
        """Get child elements having a CSS class."""
        ...

    def select_text(self, selector: str) -> list[str]:
        """Get the text of every matching descendant."""
        ...

    def get_text(self, separator: str = "", strip: bool = False) -> str:
        """Get the text of this element with its pieces joined.

        Args:
            separator: Text put between two pieces.
            strip: Trim each piece and skip the empty ones.

        Returns:
            The joined text; with the defaults it equals `text`.
        """
        ...

    def select_attr(self, selector: str, attr: str) -> list[str | None]:
        """Get an attribute of every matching descendant."""
        ...

    def __getitem__(self, name: str) -> str:
        """Get attribute value using dict-like access.

        Raises:
            KeyError: If attribute not found.
        """
        ...

    def __contains__(self, name: str) -> bool:
        """Check if attribute exists."""
        ...

    def __bool__(self) -> bool:
        """Return True: a tag is true also when it has no child elements."""
        ...

    def __len__(self) -> int:
        """Get number of child elements."""
        ...

    def __iter__(self) -> Iterator[Tag]:
        """Iterate over child elements."""
        ...

    def __eq__(self, other: object) -> bool:
        """Check if two tags reference the same element."""
        ...

    def __hash__(self) -> int:
        """Get hash value for use in sets and dicts."""
        ...

    def __repr__(self) -> str:
        """Get string representation for debugging."""
        ...

class Soup:
    """A parsed HTML document."""

    def __init__(
        self,
        html: str,
        config: SoupConfig | None = None,
    ) -> None:
        """Parse an HTML string.

        Args:
            html: HTML string to parse.
            config: Optional parsing configuration.

        Raises:
            ValueError: If the document fails to parse.
        """
        ...

    @staticmethod
    def from_file(
        path: str,
        config: SoupConfig | None = None,
    ) -> Soup:
        """Parse HTML from a file.

        Args:
            path: Path to the HTML file.
            config: Optional parsing configuration.

        Returns:
            A new Soup instance.

        Raises:
            ValueError: If the file cannot be read or fails to parse.
        """
        ...

    @staticmethod
    def from_bytes(
        data: bytes,
        encoding: str | None = None,
        *,
        fallback: str | None = None,
        config: SoupConfig | None = None,
    ) -> Soup:
        """Parse HTML from bytes, detecting their encoding.

        The encoding is chosen by the first rule that applies: byte order mark,
        `encoding`, `meta` declaration in the first 1024 bytes, `fallback`.
        A label that names no encoding is ignored.

        Args:
            data: Bytes of the document.
            encoding: Label from the transport, such as the charset of a
                Content-Type header.
            fallback: Encoding used when nothing declares one (default: UTF-8 if
                the input is valid UTF-8, windows-1252 otherwise).
            config: Optional parsing configuration.

        Raises:
            ValueError: If the document fails to parse.
        """
        ...

    @property
    def encoding(self) -> EncodingReport | None:
        """Get how the document was decoded; None unless it was parsed from bytes."""
        ...

    def get_text(self, separator: str = "", strip: bool = False) -> str:
        """Get the text of the document with its pieces joined.

        Args:
            separator: Text put between two pieces.
            strip: Trim each piece and skip the empty ones.

        Returns:
            The joined text; with the defaults it equals `text`.
        """
        ...

    @property
    def root(self) -> Tag | None:
        """Get the root element (usually <html>)."""
        ...

    @property
    def title(self) -> str | None:
        """Get the document title."""
        ...

    @property
    def text(self) -> str:
        """Get all text content with tags stripped."""
        ...

    def find(self, selector: str) -> Tag | None:
        """Find the first element matching a CSS selector.

        Args:
            selector: CSS selector string.

        Returns:
            The first matching Tag, or None if not found.

        Raises:
            ValueError: If selector syntax is invalid.
        """
        ...

    def find_all(self, selector: str) -> list[Tag]:
        """Find all elements matching a CSS selector.

        Args:
            selector: CSS selector string.

        Returns:
            List of matching Tag instances.

        Raises:
            ValueError: If selector syntax is invalid.
        """
        ...

    def select(self, selector: str) -> list[Tag]:
        """Find all elements matching a CSS selector (alias for find_all)."""
        ...

    @staticmethod
    def parse_fragment(
        html: str,
        context: str | None = None,
        config: SoupConfig | None = None,
    ) -> Soup:
        """Parse an HTML fragment in the given context element (default "body").

        Raises:
            ValueError: If the fragment fails to parse.
        """
        ...

    def find_compiled(self, selector: CompiledSelector) -> Tag | None:
        """Find the first element matching a compiled selector."""
        ...

    def select_compiled(self, selector: CompiledSelector) -> list[Tag]:
        """Find all elements matching a compiled selector."""
        ...

    def select_text(self, selector: str) -> list[str]:
        """Get the text of every matching element."""
        ...

    def select_attr(self, selector: str, attr: str) -> list[str | None]:
        """Get an attribute of every matching element."""
        ...

    def to_html(self) -> str:
        """Get the HTML representation of the document."""
        ...

    def __len__(self) -> int:
        """Get the number of nodes in the document."""
        ...

    def __repr__(self) -> str:
        """Get string representation for debugging."""
        ...

class StreamingElement:
    """The element a handler of `StreamingSoup.on_element` receives.

    Its edits are applied when the handler returns; reads reflect earlier edits.
    Every method raises RuntimeError once the handler has returned.
    """

    def tag_name(self) -> str:
        """Get the tag name."""
        ...

    def has_attribute(self, name: str) -> bool:
        """Check if the element has an attribute."""
        ...

    def get_attribute(self, name: str) -> str | None:
        """Get an attribute value with character references decoded."""
        ...

    def attributes(self) -> list[tuple[str, str]]:
        """Get all attributes as (name, value) pairs."""
        ...

    def set_attribute(self, name: str, value: str) -> None:
        """Set an attribute; the value is plain text and is escaped in the output.

        Raises:
            ValueError: If the attribute name is invalid.
        """
        ...

    def remove_attribute(self, name: str) -> None:
        """Remove an attribute, if it exists."""
        ...

    def before(self, content: str, *, html: bool = False) -> None:
        """Insert content before the element, escaped unless `html` is true."""
        ...

    def after(self, content: str, *, html: bool = False) -> None:
        """Insert content after the element, escaped unless `html` is true."""
        ...

    def prepend(self, content: str, *, html: bool = False) -> None:
        """Insert content as the first child, escaped unless `html` is true."""
        ...

    def append(self, content: str, *, html: bool = False) -> None:
        """Insert content as the last child, escaped unless `html` is true."""
        ...

    def set_inner_content(self, content: str, *, html: bool = False) -> None:
        """Replace the children, escaping the content unless `html` is true."""
        ...

    def replace(self, content: str, *, html: bool = False) -> None:
        """Replace the element, escaping the content unless `html` is true."""
        ...

    def remove(self) -> None:
        """Remove the element and its content."""
        ...

    def remove_and_keep_content(self) -> None:
        """Remove the element but keep its content."""
        ...

class StreamingSoup:
    """Parses and rewrites HTML chunk by chunk without building a document.

    Register the handlers, write the chunks, then call `end`. The bytes that
    `write` and `end` return, put together, are the rewritten document. An
    exception of a handler ends the stream, and `write` or `end` raises it.

    Attribute selectors compare values as written in the source, and text arrives
    undecoded.
    """

    def __init__(self, *, max_memory: int = 67108864) -> None:
        """Create a stream that holds at most `max_memory` bytes."""
        ...

    def on_element(self, selector: str, handler: Callable[[StreamingElement], object]) -> None:
        """Call `handler` for every element that matches the selector.

        The handler must be synchronous: an awaitable it returns raises TypeError
        from `write` or `end`.

        Raises:
            ValueError: If the selector is rejected.
            TypeError: If the handler is not callable.
            RuntimeError: If a chunk has been written already.
        """
        ...

    def on_text(self, selector: str, handler: Callable[[str], object]) -> None:
        """Call `handler` with the text inside matching elements, in pieces.

        The handler must be synchronous, as for `on_element`.

        Raises:
            ValueError: If the selector is rejected.
            TypeError: If the handler is not callable.
            RuntimeError: If a chunk has been written already.
        """
        ...

    def write(self, chunk: bytes) -> bytes:
        """Process a chunk and return the rewritten output available so far.

        Raises:
            RuntimeError: If the memory limit is exceeded or the stream cannot be
                used. An exception of a handler propagates unchanged.
        """
        ...

    def end(self) -> bytes:
        """Process the rest of the input, close the stream and return the rest.

        Raises:
            RuntimeError: As `write`.
        """
        ...

def parse_batch(
    documents: list[str],
    n_threads: int | None = None,
    config: SoupConfig | None = None,
) -> list[Soup]:
    """Parse multiple HTML documents in parallel.

    Uses Rayon for parallel processing with automatic thread pool management.

    Args:
        documents: List of HTML strings to parse.
        n_threads: Optional number of threads (defaults to CPU count).
        config: Optional parsing configuration, applied to every document.

    Returns:
        List of Soup instances in the same order as input.

    Raises:
        ValueError: If a document fails to parse; names the first failing index.
        RuntimeError: If the thread pool cannot be created.
    """
    ...

def compile_selector(selector: str) -> CompiledSelector:
    """Compile a CSS selector for repeated use.

    Raises:
        ValueError: If selector syntax is invalid.
    """
    ...
