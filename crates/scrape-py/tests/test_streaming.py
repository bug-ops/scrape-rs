"""Misuse, errors and edits of StreamingSoup (#372)."""

import gc
import inspect
import threading
import weakref

import pytest

from scrape_rs import StreamingSoup


def run(soup, html):
    return soup.write(html) + soup.end()


@pytest.mark.parametrize("register", ["on_element", "on_text"])
def test_exception_is_raised_unchanged(register):
    soup = StreamingSoup()
    boom = SystemExit(3)

    def fail(_argument):
        raise boom

    getattr(soup, register)("p", fail)

    with pytest.raises(SystemExit) as caught:
        run(soup, b"<p>x</p>")
    assert caught.value is boom
    with pytest.raises(RuntimeError, match="failed"):
        soup.end()


@pytest.mark.parametrize("register", ["on_element", "on_text"])
def test_awaitable_returned_by_a_handler_is_a_type_error(register):
    async def handler(_argument):
        pass

    soup = StreamingSoup()
    getattr(soup, register)("p", handler)

    with pytest.raises(TypeError, match="synchronous"):
        run(soup, b"<p>x</p>")
    with pytest.raises(RuntimeError, match="failed"):
        soup.end()


def test_calls_from_a_handler_are_rejected():
    soup = StreamingSoup()
    errors = []

    def reenter(_element):
        for call in (lambda: soup.write(b"x"), soup.end, lambda: soup.on_text("a", print)):
            with pytest.raises(RuntimeError) as caught:
                call()
            errors.append(str(caught.value))

    soup.on_element("p", reenter)

    assert run(soup, b"<p></p>") == b"<p></p>"
    assert len(errors) == 3
    assert all("while it processes" in error for error in errors)


def test_another_thread_is_rejected_while_a_handler_runs():
    soup = StreamingSoup()
    errors = []

    def other_thread():
        try:
            soup.write(b"x")
        except RuntimeError as error:
            errors.append(error)

    def handler(_element):
        thread = threading.Thread(target=other_thread)
        thread.start()
        thread.join()

    soup.on_element("p", handler)

    assert run(soup, b"<p></p>") == b"<p></p>"
    assert len(errors) == 1


def test_registration_after_write_and_use_after_end():
    soup = StreamingSoup()
    soup.write(b"<p>")
    with pytest.raises(RuntimeError, match="before the first write"):
        soup.on_text("p", print)
    soup.end()
    for call in (lambda: soup.write(b"<p>"), soup.end, lambda: soup.on_text("p", print)):
        with pytest.raises(RuntimeError, match="ended"):
            call()


def test_kept_element_is_rejected():
    soup = StreamingSoup()
    kept = []
    soup.on_element("p", kept.append)
    run(soup, b"<p></p>")

    for call in (kept[0].tag_name, kept[0].remove, lambda: kept[0].before("x")):
        with pytest.raises(RuntimeError, match="inside its handler"):
            call()


def test_rejected_arguments_leave_the_stream_usable():
    soup = StreamingSoup()
    with pytest.raises(ValueError, match=r"div\["):
        soup.on_element("div[", print)
    with pytest.raises(TypeError):
        soup.on_element("p", 5)
    with pytest.raises(TypeError):
        soup.write("<p>")
    with pytest.raises(OverflowError):
        StreamingSoup(max_memory=-1)

    def check(element):
        with pytest.raises(ValueError, match="attribute name"):
            element.set_attribute("a b", "v")

    soup.on_element("p", check)

    assert run(soup, b"<p></p>") == b"<p></p>"


def test_element_reads_and_edits():
    def edit(element):
        assert element.attributes() == [("id", "a&b")]
        assert element.get_attribute("missing") is None
        element.prepend("<b>", html=True)
        element.append("<c>")

    soup = StreamingSoup()
    soup.on_element("div", edit)
    soup.on_element("i", lambda el: el.replace("<u></u>", html=True))
    soup.on_element("s", lambda el: el.remove_and_keep_content())
    soup.on_element("q", lambda el: el.remove())

    out = run(soup, b'<div id="a&amp;b">t</div><i>x</i><s>y</s><q>z</q>')

    assert out == b'<div id="a&amp;b"><b>t&lt;c&gt;</div><u></u>y'


def test_edit_of_an_element_without_an_end_tag_raises():
    soup = StreamingSoup()
    soup.on_element("li", lambda el: el.remove())

    with pytest.raises(RuntimeError, match="<li>"):
        soup.write(b"<ul><li>a<li>b</ul>")

    soup = StreamingSoup()
    soup.on_element("p", lambda el: el.append("x"))
    soup.write(b"<p>a")

    with pytest.raises(RuntimeError, match="<p>"):
        soup.end()


def test_default_memory_limit_is_the_core_one():
    signature = inspect.signature(StreamingSoup)
    assert signature.parameters["max_memory"].default == 64 * 1024 * 1024


@pytest.mark.parametrize("written", [False, True])
@pytest.mark.parametrize(
    "register",
    [
        lambda stream, handler: stream.on_element("p", handler),
        lambda stream, handler: stream.on_doctype(handler),
        lambda stream, handler: stream.on_comment(handler),
        lambda stream, handler: stream.on_document_end(handler),
    ],
    ids=["on_element", "on_doctype", "on_comment", "on_document_end"],
)
def test_stream_in_a_reference_cycle_is_collected(register, written):
    class Owner:
        def __init__(self):
            self.stream = StreamingSoup()
            register(self.stream, self.handle)

        def handle(self, _element):
            pass

    owner = Owner()
    if written:
        owner.stream.write(b"<p></p>")
    reference = weakref.ref(owner)

    del owner
    gc.collect()

    assert reference() is None


DOCUMENT_HANDLERS = [
    ("on_doctype", b"<!DOCTYPE html><p></p>"),
    ("on_comment", b"<p><!--c--></p>"),
    ("on_document_end", b"<p></p>"),
]


@pytest.mark.parametrize(("register", "html"), DOCUMENT_HANDLERS)
def test_exception_of_a_document_handler_is_raised_unchanged(register, html):
    soup = StreamingSoup()
    boom = SystemExit(3)

    def fail(_argument):
        raise boom

    getattr(soup, register)(fail)

    with pytest.raises(SystemExit) as caught:
        run(soup, html)
    assert caught.value is boom
    with pytest.raises(RuntimeError, match="failed"):
        soup.end()


@pytest.mark.parametrize(("register", "html"), DOCUMENT_HANDLERS)
def test_awaitable_returned_by_a_document_handler_is_a_type_error(register, html):
    async def handler(_argument):
        pass

    soup = StreamingSoup()
    getattr(soup, register)(handler)

    with pytest.raises(TypeError, match="synchronous"):
        run(soup, html)
    with pytest.raises(RuntimeError, match="failed"):
        soup.end()


def test_kept_comment_and_document_end_are_rejected():
    kept = []
    soup = StreamingSoup()
    soup.on_comment(kept.append)
    soup.on_document_end(kept.append)

    assert run(soup, b"<!--c-->") == b"<!--c-->"

    comment, end = kept
    for use in (
        comment.text,
        comment.remove,
        lambda: comment.replace("x"),
        lambda: end.append("x"),
    ):
        with pytest.raises(RuntimeError, match="inside its handler"):
            use()


def test_comment_kept_after_its_handler_raised_is_rejected():
    kept = []
    soup = StreamingSoup()

    def fail(comment):
        kept.append(comment)
        raise ValueError("boom")

    soup.on_comment(fail)

    with pytest.raises(ValueError, match="boom"):
        run(soup, b"<!--c-->")
    with pytest.raises(RuntimeError, match="inside its handler"):
        kept[0].text()


def test_kept_doctype_stays_readable():
    kept = []
    soup = StreamingSoup()
    soup.on_doctype(kept.append)
    run(soup, b"<!DOCTYPE html>")

    assert kept[0].name() == "html"
