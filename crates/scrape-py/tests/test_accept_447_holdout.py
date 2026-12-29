"""Holdout acceptance tests for the Python part of the #447 batch."""

import pytest

from scrape_rs import Soup, StreamingSoup


@pytest.mark.parametrize("selector", ["a.x[href]", ":not(.y)", "a, b"])
def test_compound_selectors_stay_supported(selector):
    StreamingSoup().on_element(selector, lambda _el: None)


def test_utf16_label_fails_the_stream():
    soup = StreamingSoup(encoding="utf-16le")
    with pytest.raises(ValueError):
        soup.write(b"<p>x</p>")
    with pytest.raises(Exception, match="the stream failed on an earlier call"):
        soup.write(b"x")


def test_pass_through_is_off_by_default():
    soup = StreamingSoup()
    soup.write(b"<p>")
    assert soup.passed_through is False


def test_document_end_runs_inside_end_only():
    calls = []
    soup = StreamingSoup()
    soup.on_document_end(lambda _end: calls.append(1))
    soup.write(b"<p></p>")
    assert calls == []
    soup.end()
    assert calls == [1]


def test_parse_xml_decodes_references_and_keeps_unknown_entities():
    soup = Soup.parse_xml("<r>a&amp;&nbsp;</r>")
    assert soup.find("r").text == "a&&nbsp;"
