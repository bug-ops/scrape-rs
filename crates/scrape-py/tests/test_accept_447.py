"""Acceptance tests for the Python part of the #447 batch."""

import pathlib

import pytest

from scrape_rs import Soup, StreamingSoup, parse_batch_bytes

CYRILLIC = b'<p title="\xcf\xf0">\xcf</p>'


def rewrite(soup, chunks):
    return b"".join([soup.write(chunk) for chunk in chunks] + [soup.end()])


def value(obj, name):
    member = getattr(obj, name)
    return member() if callable(member) else member


def noop(_el):
    pass


def test_register_after_first_write_is_refused():
    soup = StreamingSoup()
    soup.write(b"<p>")
    with pytest.raises(Exception, match="handlers must be registered before the first write"):
        soup.on_element("a", noop)


def test_call_from_a_handler_is_refused_as_busy():
    errors = []
    soup = StreamingSoup()

    def reenter(_el):
        try:
            soup.write(b"x")
        except Exception as error:  # noqa: BLE001
            errors.append(str(error))

    soup.on_element("a", reenter)
    soup.write(b"<a>")

    assert len(errors) == 1
    assert "the stream cannot be used while it processes a chunk" in errors[0]


def test_call_after_end_is_refused():
    soup = StreamingSoup()
    soup.end()
    with pytest.raises(Exception, match="the stream has ended"):
        soup.write(b"x")


def test_call_after_a_failure_is_refused():
    soup = StreamingSoup()
    soup.on_element("a", lambda _el: 1 / 0)
    with pytest.raises(ZeroDivisionError):
        soup.write(b"<a>")
    with pytest.raises(Exception, match="the stream failed on an earlier call"):
        soup.write(b"x")


@pytest.mark.parametrize("selector", ["div p", "a > b", "li:first-child", "a, div p"])
def test_tree_dependent_selector_is_rejected(selector):
    soup = StreamingSoup()
    for register in (soup.on_element, soup.on_text):
        with pytest.raises(ValueError):
            register(selector, noop)


def test_attribute_selector_compares_decoded_value():
    seen = []
    soup = StreamingSoup()
    soup.on_element('a[title="A & B"]', lambda el: seen.append(el.tag_name()))
    rewrite(soup, [b'<a title="A &amp; B">'])
    assert seen == ["a"]


def test_encoding_label_decodes_a_page_without_meta():
    titles = []
    soup = StreamingSoup(encoding="windows-1251")
    soup.on_element("p", lambda el: titles.append(el.get_attribute("title")))
    rewrite(soup, [CYRILLIC])
    assert titles == ["\u041f\u0440"]


def test_pass_through_copies_the_input_and_sets_the_flag():
    data = b'<a title="' + b"x" * 4000 + b'">t</a>'
    soup = StreamingSoup(max_memory=1024, pass_through_on_memory_limit=True)
    soup.on_element("a", noop)
    out = rewrite(soup, [data[i : i + 100] for i in range(0, len(data), 100)])
    assert out == data
    assert soup.passed_through


def test_document_handlers_see_doctype_comments_and_end():
    seen = []
    soup = StreamingSoup()
    soup.on_doctype(lambda d: seen.append(value(d, "name")))

    def comment(c):
        seen.append(value(c, "text"))
        c.remove()

    soup.on_comment(comment)
    soup.on_document_end(lambda end: end.append("<hr>", html=True))
    out = rewrite(soup, [b"<!DOCTYPE html><!--c--><p></p>"])
    assert seen == ["html", "c"]
    assert out == b"<!DOCTYPE html><p></p><hr>"


def test_parse_fragment_bytes_and_batch_bytes_use_the_label():
    soup = Soup.parse_fragment_bytes(CYRILLIC, encoding="windows-1251")
    assert soup.find("p").text == "\u041f"
    batch = parse_batch_bytes([CYRILLIC, b"<p>b</p>"], encoding="windows-1251")
    assert [s.find("p").text for s in batch] == ["\u041f", "b"]


def test_parse_xml_keeps_names_and_case():
    soup = Soup.parse_xml('<Feed><media:Title lastMod="1">t</media:Title></Feed>')
    title = soup.find(r"media\:title")
    assert title.name == "media:Title"
    assert title.get("lastMod") == "1"


def test_get_ignores_attribute_name_case_on_html():
    tag = Soup('<div ID="x" Data-K="1"></div>').find("[ID]")
    assert tag.get("ID") == "x"
    assert tag.has_attr("DATA-K")


class CustomPath:
    def __init__(self, path):
        self.path = path

    def __fspath__(self):
        return str(self.path)


@pytest.mark.parametrize("wrap", [str, pathlib.Path, CustomPath])
def test_from_file_accepts_path_like(tmp_path, wrap):
    page = tmp_path / "page.html"
    page.write_text("<p>x</p>")
    assert Soup.from_file(wrap(page)).find("p").text == "x"
