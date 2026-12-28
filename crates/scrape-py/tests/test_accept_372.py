"""Acceptance tests for #372 in Python: StreamingSoup."""

import pytest

from scrape_rs import StreamingSoup


def rewrite(soup, chunks):
    return b"".join([soup.write(chunk) for chunk in chunks] + [soup.end()])


def test_handlers_see_elements_and_text_split_across_chunks():
    hrefs, text = [], []
    soup = StreamingSoup()
    soup.on_element("a[href]", lambda el: hrefs.append(el.get_attribute("href")))
    soup.on_text("p", text.append)

    out = rewrite(soup, [b"<a hr", b"ef='/?a=1&amp;b=2'>l</a><p>a &amp", b"; b</p>"])

    assert hrefs == ["/?a=1&b=2"]
    assert "".join(text) == "a &amp; b"
    assert out == b"<a href='/?a=1&amp;b=2'>l</a><p>a &amp; b</p>"


def test_element_edits_are_applied_to_the_output():
    def edit(el):
        assert el.tag_name() == "a"
        el.set_attribute("rel", "x")
        assert el.has_attribute("rel")
        el.remove_attribute("id")
        el.before("<b>")
        el.after("<i></i>", html=True)
        el.set_inner_content("<n>")

    soup = StreamingSoup()
    soup.on_element("a", edit)

    out = rewrite(soup, [b"<a id=k>old</a>"])

    assert out == b'&lt;b&gt;<a rel="x">&lt;n&gt;</a><i></i>'


def test_output_is_returned_before_the_input_ends():
    soup = StreamingSoup()
    soup.on_element("a", lambda _el: None)

    assert soup.write(b"<p>first</p><a></a>") != b""


def test_handler_exception_propagates_unchanged_and_ends_the_stream():
    boom = KeyError("boom")

    def fail(_el):
        raise boom

    soup = StreamingSoup()
    soup.on_element("a", fail)

    with pytest.raises(KeyError) as caught:
        soup.write(b"<a></a>")
    assert caught.value is boom
    with pytest.raises(Exception, match="."):
        soup.write(b"<p></p>")


def test_memory_limit_is_configurable():
    soup = StreamingSoup(max_memory=64 * 1024)
    soup.on_element("a", lambda _el: None)

    with pytest.raises(Exception, match="(?i)memory"):
        for chunk in [b'<a title="'] + [b"x" * 4096] * 64:
            soup.write(chunk)
