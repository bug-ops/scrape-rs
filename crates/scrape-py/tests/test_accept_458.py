"""Acceptance tests for #456, #458 and #459 in Python."""

import gc
import weakref

import pytest

from scrape_rs import StreamingSoup


def run(soup, *chunks):
    return b"".join([*(soup.write(chunk) for chunk in chunks), soup.end()])


def oversized():
    return b"<a title='" + b"y" * 8192 + b"'>x</a>"


def split(data):
    """Cut at 3/4: a tag split across writes is held whole, and only held bytes count."""
    cut = len(data) * 3 // 4
    return data[:cut], data[cut:]


def test_on_end_tag_inserts_around_the_end_tag():
    soup = StreamingSoup()
    names = []

    def end_tag(end):
        names.append(end.tag_name())
        end.before("<i>", html=True)
        end.before("<t>")
        end.after("<b>", html=True)

    soup.on_end_tag("div", end_tag)

    assert run(soup, b"<DIV>x</DIV>y") == b"<DIV>x<i>&lt;t&gt;</DIV><b>y"
    assert names == ["div"]


def test_end_tag_cannot_be_used_after_its_handler():
    soup = StreamingSoup()
    lent = []
    soup.on_end_tag("p", lent.append)
    run(soup, b"<p>x</p>")

    with pytest.raises(RuntimeError, match="the end tag can only be used inside its handler"):
        lent[0].before("x")


def test_on_pass_through_appends_before_the_unchanged_bytes():
    soup = StreamingSoup(max_memory=4096, pass_through_on_memory_limit=True)
    soup.on_element("a", lambda el: el.set_attribute("rel", "n"))
    soup.on_pass_through(lambda switch: switch.append("<m>", html=True))

    output = run(soup, b"<a>1</a>", *split(oversized()), b"<a>2</a>")

    assert output == b'<a rel="n">1</a><m>' + oversized() + b"<a>2</a>"


def test_raw_nul_in_a_value_is_matched():
    soup = StreamingSoup()
    seen = []
    soup.on_element('p[title="x\\FFFD y"]', lambda el: seen.append(el.tag_name()))

    run(soup, b'<p title="x\0y">t</p>')

    assert seen == ["p"]


def test_new_handlers_cannot_be_registered_after_a_write():
    soup = StreamingSoup()
    soup.write(b"<p>")

    for call in (lambda: soup.on_end_tag("p", print), lambda: soup.on_pass_through(print)):
        with pytest.raises(RuntimeError, match="before the first write"):
            call()


@pytest.mark.parametrize("written", [False, True])
@pytest.mark.parametrize(
    "register",
    [
        lambda stream, handler: stream.on_end_tag("p", handler),
        lambda stream, handler: stream.on_pass_through(handler),
    ],
    ids=["on_end_tag", "on_pass_through"],
)
def test_stream_its_new_handler_refers_to_is_collected(register, written):
    class Owner:
        def __init__(self):
            self.stream = StreamingSoup()

    owner = Owner()
    register(owner.stream, lambda _argument, owner=owner: owner)
    if written:
        owner.stream.write(b"<p>a</p>")
    reference = weakref.ref(owner)

    del owner
    gc.collect()

    assert reference() is None
