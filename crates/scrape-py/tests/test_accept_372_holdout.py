"""Holdout acceptance tests for #372 in Python."""

import pytest

from scrape_rs import StreamingSoup


def test_remaining_content_methods_and_attributes():
    seen = []

    def edit(el):
        seen.append(dict(el.attributes()))
        el.prepend("p")
        el.append("q")

    soup = StreamingSoup()
    soup.on_element("a", edit)
    soup.on_element("b", lambda el: el.replace("<r>", html=True))
    soup.on_element("i", lambda el: el.remove())
    soup.on_element("u", lambda el: el.remove_and_keep_content())

    out = soup.write(b"<a k=v>-</a><b>1</b><i>2</i><u>3</u>") + soup.end()

    assert seen == [{"k": "v"}]
    assert out == b"<a k=v>p-q</a><r>3"


def test_invalid_selector_is_rejected_at_registration():
    with pytest.raises(Exception, match="."):
        StreamingSoup().on_element("div[", lambda _el: None)
