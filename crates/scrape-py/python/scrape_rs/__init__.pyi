"""Type stubs for scrape_rs."""

import os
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
    max_attributes: int
    """Maximum number of attributes on one tag of HTML input."""
    max_extra_nodes: int
    """Number of nodes an HTML parse may create beyond what the input accounts for."""

    def __init__(
        self,
        max_depth: int = 512,
        strict_mode: bool = False,
        preserve_whitespace: bool = False,
        include_comments: bool = False,
        max_attributes: int = 1024,
        max_extra_nodes: int = 100000,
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
        path: str | os.PathLike[str],
        config: SoupConfig | None = None,
    ) -> Soup:
        """Parse HTML from a file.

        Args:
            path: Path to the HTML file, as `str` or `os.PathLike[str]`.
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
    def parse_fragment_bytes(
        data: bytes,
        encoding: str | None = None,
        *,
        context: str | None = None,
        fallback: str | None = None,
        config: SoupConfig | None = None,
    ) -> Soup:
        """Parse an HTML fragment from bytes, detecting their encoding.

        Args:
            data: Bytes of the fragment.
            encoding: As for `from_bytes`.
            context: Optional context element name (default: "body").
            fallback: As for `from_bytes`.
            config: Optional parsing configuration.

        Returns:
            A new Soup instance whose `encoding` says how the bytes were decoded.

        Raises:
            ValueError: If the fragment fails to parse.
        """
        ...

    @staticmethod
    def parse_xml(xml: str, config: SoupConfig | None = None) -> Soup:
        """Parse an XML document; names and their case are kept as written.

        Args:
            xml: XML string to parse.
            config: Optional parsing configuration. In strict mode malformed
                input is an error; otherwise the parser recovers.

        Returns:
            A new Soup instance.

        Raises:
            ValueError: If nesting exceeds `max_depth`, or in strict mode on
                malformed input.
        """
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

    # Elements without an end tag

    The stream does not infer optional end tags. A non-void element written without its own, such
    as `<p>x` or an `<li>` followed by the next one, stays open until the end tag of an enclosing
    element closes it or the input ends. Everything up to there counts as its content, so
    `set_inner_content`, `replace` and `remove` drop the following siblings too.

    Nothing tells the caller that this happened, and edits of the end of the element behave as
    follows:

    - at the end of the input, `append` and `after` content is lost;
    - at an enclosing end tag, `append` content is written before that tag and `after` content
      behind it, and `replace`, `remove` and `remove_and_keep_content` delete that tag;
    - one end tag makes these changes for one element only: the outermost one it closes, its own
      element included, that was edited with `append`, `after`, `replace`, `remove` or
      `remove_and_keep_content`. Those of the elements inside it are dropped. Other edits of an
      outer element, such as `set_attribute`, `prepend` or `set_inner_content`, do not count.

    `before` and `prepend` are not affected. Void elements such as `<br>` and
    `<img>` have no content, so none of this applies to them.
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
        """Insert content after the element, escaped unless `html` is true.

        See the class notes on elements without an end tag.
        """
        ...

    def prepend(self, content: str, *, html: bool = False) -> None:
        """Insert content as the first child, escaped unless `html` is true."""
        ...

    def append(self, content: str, *, html: bool = False) -> None:
        """Insert content as the last child, escaped unless `html` is true.

        See the class notes on elements without an end tag.
        """
        ...

    def set_inner_content(self, content: str, *, html: bool = False) -> None:
        """Replace the children, escaping the content unless `html` is true.

        See the class notes on elements without an end tag.
        """
        ...

    def replace(self, content: str, *, html: bool = False) -> None:
        """Replace the element, escaping the content unless `html` is true.

        See the class notes on elements without an end tag.
        """
        ...

    def remove(self) -> None:
        """Remove the element and its content.

        See the class notes on elements without an end tag.
        """
        ...

    def remove_and_keep_content(self) -> None:
        """Remove the element but keep its content.

        See the class notes on elements without an end tag.
        """
        ...

class StreamingDoctype:
    """The doctype declaration a handler of `StreamingSoup.on_doctype` receives."""

    def name(self) -> str | None:
        """Get the name, lowercased."""
        ...

    def public_id(self) -> str | None:
        """Get the public identifier."""
        ...

    def system_id(self) -> str | None:
        """Get the system identifier."""
        ...

class StreamingComment:
    """The comment a handler of `StreamingSoup.on_comment` receives.

    Its edits are applied when the handler returns. Every method raises
    RuntimeError once the handler has returned.
    """

    def text(self) -> str:
        """Get the text between `<!--` and `-->`, as written in the source."""
        ...

    def remove(self) -> None:
        """Remove the comment from the output."""
        ...

    def replace(self, content: str, *, html: bool = False) -> None:
        """Replace the whole comment, escaping the content unless `html` is true."""
        ...

class StreamingDocumentEnd:
    """The end of the document, as a handler of `on_document_end` receives it.

    Every method raises RuntimeError once the handler has returned.
    """

    def append(self, content: str, *, html: bool = False) -> None:
        """Append after everything the input produced, escaped unless `html` is true."""
        ...

class StreamingEndTag:
    """The end tag a handler of `StreamingSoup.on_end_tag` receives.

    Its edits are applied when the handler returns. Every method raises
    RuntimeError once the handler has returned.
    """

    def tag_name(self) -> str:
        """Get the tag name, lowercased."""
        ...

    def before(self, content: str, *, html: bool = False) -> None:
        """Insert content before the end tag, escaped unless `html` is true."""
        ...

    def after(self, content: str, *, html: bool = False) -> None:
        """Insert content after the end tag, escaped unless `html` is true."""
        ...

class StreamingPassThrough:
    """The switch to pass-through, as a handler of `on_pass_through` receives it.

    Every method raises RuntimeError once the handler has returned.
    """

    def append(self, content: str, *, html: bool = False) -> None:
        """Write content before the first unchanged byte, escaped unless `html` is true.

        The switch can fall inside a comment, a tag or raw text such as a script,
        so appended content is not guaranteed to be read as markup, and a marker
        such as `<!-- cut -->` can end a comment early and expose its content. To
        be certain, use the handler only as a signal and append nothing.

        Never append untrusted data: escaping does not make it safe there, and
        inside a script even escaped text runs as code.
        """
        ...

class StreamingSoup:
    """Parses and rewrites HTML chunk by chunk without building a document.

    Register the handlers, write the chunks, then call `end`. The bytes that
    `write` and `end` return, put together, are the rewritten document. An
    exception of a handler ends the stream, and `write` or `end` raises it.

    Selectors are matched from the start tag alone, so combinators and
    pseudo-classes that depend on other elements, such as `:first-child`, are
    rejected. Character references in attribute values are decoded before the
    comparison. Text arrives undecoded.
    """

    def __init__(
        self,
        *,
        max_memory: int = 67108864,
        encoding: str | None = None,
        pass_through_on_memory_limit: bool = False,
    ) -> None:
        """Create a stream.

        Args:
            max_memory: Limit of the memory the parser holds, in bytes. A limit
                below about 4 KiB can be too small even for a short document.
            encoding: Label of the encoding of the input, such as the charset of
                a Content-Type header. A byte order mark wins over it, and it
                wins over a `meta` declaration. A label that names no encoding
                is ignored.
            pass_through_on_memory_limit: At the memory limit, copy the rest of
                the input to the output unchanged instead of failing. No handler
                runs on the rest except `on_pass_through`, so do not use it with
                handlers that remove unsafe content.
        """
        ...

    @property
    def passed_through(self) -> bool:
        """Whether input is copied unchanged because the memory limit was reached.

        Inside a handler, the value from before the current call.
        """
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

    def on_end_tag(self, selector: str, handler: Callable[[StreamingEndTag], object]) -> None:
        """Call `handler` at the end tag of every element that matches the selector.

        Void and implicitly closed elements have no end tag. The handler must be
        synchronous, as for `on_element`.

        Raises:
            ValueError: If the selector is rejected.
            TypeError: If the handler is not callable.
            RuntimeError: If a chunk has been written already.
        """
        ...

    def on_pass_through(self, handler: Callable[[StreamingPassThrough], object]) -> None:
        """Call `handler` once, when the memory limit makes the stream pass through.

        It runs inside the `write` or `end` that reaches the limit, only with
        `pass_through_on_memory_limit`. The switch can fall inside a comment, a tag
        or raw text such as a script, so appended content is not guaranteed to be
        read as markup, and a marker such as `<!-- cut -->` can end a comment early
        and expose its content. To be certain, use the handler only as a signal and
        append nothing.

        Raises:
            TypeError: If the handler is not callable.
            RuntimeError: If a chunk has been written already.
        """
        ...

    def on_doctype(self, handler: Callable[[StreamingDoctype], object]) -> None:
        """Call `handler` for the doctype declaration.

        Raises:
            TypeError: If the handler is not callable.
            RuntimeError: If a chunk has been written already.
        """
        ...

    def on_comment(self, handler: Callable[[StreamingComment], object]) -> None:
        """Call `handler` for every comment of the document.

        Raises:
            TypeError: If the handler is not callable.
            RuntimeError: If a chunk has been written already.
        """
        ...

    def on_document_end(self, handler: Callable[[StreamingDocumentEnd], object]) -> None:
        """Call `handler` once, inside `end`, where content can be appended.

        It does not run if the stream passed the input through.

        Raises:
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

def parse_batch_bytes(
    documents: list[bytes],
    encoding: str | None = None,
    *,
    fallback: str | None = None,
    n_threads: int | None = None,
    config: SoupConfig | None = None,
) -> list[Soup]:
    """Decode and parse multiple HTML documents given as bytes, in parallel.

    Args:
        documents: List of documents, each as bytes.
        encoding: Label from the transport, applied to every document, as for
            `Soup.from_bytes`.
        fallback: Encoding used when nothing declares one.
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
