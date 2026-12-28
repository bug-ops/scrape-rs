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


def test_default_memory_limit_is_the_core_one():
    signature = inspect.signature(StreamingSoup)
    assert signature.parameters["max_memory"].default == 64 * 1024 * 1024


@pytest.mark.parametrize("written", [False, True])
def test_stream_in_a_reference_cycle_is_collected(written):
    class Owner:
        def __init__(self):
            self.stream = StreamingSoup()
            self.stream.on_element("p", self.handle)

        def handle(self, _element):
            pass

    owner = Owner()
    if written:
        owner.stream.write(b"<p></p>")
    reference = weakref.ref(owner)

    del owner
    gc.collect()

    assert reference() is None
