"""Type stubs for scrape_rs."""

from collections.abc import Iterator
from typing import TypeVar, overload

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
