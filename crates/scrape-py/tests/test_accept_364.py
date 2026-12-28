"""Acceptance tests for #364 in Python: byte input."""

import pytest

from scrape_rs import Soup, SoupConfig

CYRILLIC = '<meta charset="windows-1251"><h1>Привет</h1>'.encode("cp1251")


def report(soup):
    encoding = soup.encoding
    return encoding.name, encoding.source, encoding.had_replacements


def test_from_bytes_reports_the_encoding():
    soup = Soup.from_bytes(CYRILLIC)
    assert soup.find("h1").text == "Привет"
    assert report(soup) == ("windows-1251", "meta", False)


def test_from_bytes_takes_label_fallback_and_config():
    body = "<p>Привет</p>".encode("cp1251")
    assert report(Soup.from_bytes(body, "windows-1251")) == ("windows-1251", "caller", False)
    assert report(Soup.from_bytes(body, fallback="windows-1251"))[1] == "fallback"
    with pytest.raises(ValueError):
        Soup.from_bytes(b"<div><div><div>", config=SoupConfig(max_depth=2))


def test_str_input_has_no_encoding():
    assert Soup("<p>x</p>").encoding is None
