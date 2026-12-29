"""Holdout acceptance tests for #458 and #459 in Python."""

import pytest

from scrape_rs import StreamingSoup


def oversized():
    return b"<a title='" + b"y" * 8192 + b"'>x</a>"


def split(data):
    """Cut at 3/4: a tag split across writes is held whole, and only held bytes count."""
    cut = len(data) * 3 // 4
    return data[:cut], data[cut:]


def test_pass_through_cannot_be_used_after_its_handler():
    soup = StreamingSoup(max_memory=4096, pass_through_on_memory_limit=True)
    soup.on_element("a", lambda _: None)
    lent = []
    soup.on_pass_through(lent.append)
    for chunk in split(oversized()):
        soup.write(chunk)

    with pytest.raises(RuntimeError, match="the pass-through can only be used inside its handler"):
        lent[0].append("x")


@pytest.mark.parametrize("register", ["on_end_tag", "on_pass_through"])
def test_exception_of_a_new_handler_is_raised_unchanged(register):
    soup = StreamingSoup(max_memory=4096, pass_through_on_memory_limit=True)
    boom = KeyError("boom")

    def fail(_argument):
        raise boom

    if register == "on_end_tag":
        soup.on_end_tag("p", fail)
        chunks = [b"<p></p>"]
    else:
        soup.on_element("a", lambda _: None)
        soup.on_pass_through(fail)
        chunks = split(oversized())

    with pytest.raises(KeyError) as caught:
        for chunk in chunks:
            soup.write(chunk)
    assert caught.value is boom
    with pytest.raises(RuntimeError, match="failed"):
        soup.end()
